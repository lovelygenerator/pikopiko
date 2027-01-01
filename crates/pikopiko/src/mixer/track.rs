//! トラックのミキサーの本体（[`TrackMixer`]）。
//!
//! 何のためにあるか：音源が作ったトラックごとの音を、音源によらない同じ流れで混ぜる。`va`・`sfx`・`sfx-hd` が使う。
//!
//! ```text
//! トラック：バスで受けた音を足す → trim → チェーン（FxChain::standard）→ fader → （鳴らさないトラックはここまで）
//!          → サイドチェイン（duck）とパン（モノの成分は等パワー・広がりはバランス。`pan.rs`）→ バス（bus）か全体へ ＋ リバーブ・ディレイ・コーラスへの送り
//!          →（逆再生リバーブを使う曲では）遅らせて手前に膨らみを足す ＋ 弦の共鳴への送り
//!          →（出口につないだトラックは）全体へ混ぜずに出口の枠へ（[`TrackMixer::route_out`]。master は掛ける）
//!          →（音源を組み合わせた曲で、曲全体のミキサーのバスへ送るトラックは）全体へ混ぜずに送りの枠へ
//!            （[`TrackMixer::route_bus`]。master の前）
//! 全体：センドの戻りと混ぜる → master（master / 100 × 0.5）→ ショットの音を足す → マスターのチェーン（FxChain::master。
//!       最後に先読みのリミッター）
//! ```
//!
//! パラメータはトラックごとの値の並びと音源全体の値の並び（どちらも [`param`](super::param) の番号）を、呼ぶ側が
//! 持って渡す（[`Strip`]）。値を変えたら [`TrackMixer::touch`] を呼ぶ（チェーンは値が変わらないあいだ係数の計算を
//! 飛ばすので、変わったことを知らせる）。
//!
//! 音源ごとの事情は [`Strip`] で受け取る：エフェクトへの揺れ（LFO で動かす EQ・歪み・グラニュラー）、パン・リバーブ・
//! ディレイへの揺れ、音の頭（逆再生リバーブ）、弦の共鳴に応える弦。どれも既定（揺れ 0・頭なし・弦なし）なら何もしない。
//! 層（`va` の `@layer2`）は音の作り方と結びつくので音源の側で親の入力に足してから渡す。
//!
//! 守っている約束：[`TrackMixer::process`] はメモリを確保しない（チェーン・センド・遅延線は作るときに確保する）。
//! 計算の順は `va` が自分で混ぜていたときと同じで、`va` の音は 1 サンプルも変わらない。

use super::dsp;
use super::fx::send::{self, Chorus, SendBus, SendCtx, Sends};
use super::fx::{granular, FxChain, Params};
use super::limiter::{lookahead_frames, Limiter};
use super::m;
use super::pan::Pan;
use super::param;
use super::rrev::RrevBank;
use crate::compiler::song::MAX_OUTS;

/// `bus` で送り先にできるトラックの数（`audible` のビットと同じ 32）。ないトラックへ送った音は鳴らない。
const BUS_TRACKS: usize = 32;

/// シマー 100 のときに、余韻の見積もりに足す秒数（シマーは残響を何度も戻すので、そのぶん長く鳴る）。
const SHIMMER_TAIL_SECS: f32 = 4.0;

/// サイドチェインの「沈み終わり・戻り始め」の角を丸める時間の、沈む時間に対する比。
const DUCK_SMOOTH_RATIO: f32 = 0.8;

/// トラック 1 本ぶんの、ミキサーへの入力。
#[derive(Clone, Copy)]
pub(crate) struct Strip<'a> {
    /// ミキサーに入る前のトラックの音（左右）。
    pub(crate) input: [f32; 2],
    /// トラックの値の並び（[`param`](super::param) の番号。音源の並びをそのまま渡してよい）。
    pub(crate) params: &'a [u32],
    /// チェーンに渡す値と揺れ。`None` なら `params` だけ（揺れなし）。世代はミキサーが付ける。
    pub(crate) fx: Option<Params<'a>>,
    /// パン・リバーブ・ディレイの量への揺れ（LFO・スロット。パンは ±8、送りは ±50 の目盛りに掛ける前の値）。
    /// 0 なら揺らさない。
    pub(crate) pan_mod: f32,
    pub(crate) rev_mod: f32,
    pub(crate) dly_mod: f32,
    /// このフレームで音の頭が来たか（逆再生リバーブが膨らみを作る目印）。
    pub(crate) onset: bool,
    /// 弦の共鳴に応える弦（ビットの表。`reso` が 0 なら使わない）。
    pub(crate) reso_free: u128,
}

impl<'a> Strip<'a> {
    /// 揺れも音の頭も弦もない、ふつうのトラック。
    pub(crate) fn plain(input: [f32; 2], params: &'a [u32]) -> Self {
        Strip {
            input,
            params,
            fx: None,
            pan_mod: 0.0,
            rev_mod: 0.0,
            dly_mod: 0.0,
            onset: false,
            reso_free: 0,
        }
    }
}

/// トラックのミキサー（トラック数は作るときに決める）。
pub(crate) struct TrackMixer {
    /// トラックごとのチェーン。
    fx: Vec<FxChain>,
    /// バスで送られてきた音（送り先のトラックごと。1 サンプルのあいだだけ使う）。
    bus_in: Vec<[f32; 2]>,
    /// リバーブ・ディレイ・コーラス・弦の共鳴（音源全体で 1 つ）。
    sends: SendBus,
    /// マスターのチェーン（リミッターの前まで）。
    master_fx: FxChain,
    /// 最後のリミッター（先読みつき）と、掛けるか（ゲーム全体のミキサーで鳴らすときは外す。
    /// [`TrackMixer::set_master_limiter`]）。
    limiter: Limiter,
    limiter_on: bool,
    /// 逆再生リバーブの先読み（使う曲だけ。[`TrackMixer::with_rrev`]）。
    rrev: Option<RrevBank>,
    /// 次の `process` で、マスターのチェーンの前に足す音（ショット、[`TrackMixer::set_input`]）。
    input: [f32; 2],
    /// サイドチェインの沈み具合（0〜1）と、沈んでいく途中か、角を丸めた値（実際に掛けるのはこちら）。
    duck: f32,
    duck_attack: bool,
    duck_smooth: f32,
    /// サイドチェインの戻り・沈み・角の丸めの係数の覚え書き（パラメータが変わったときだけ求め直す）。
    duck_coefs: [dsp::CoefCache; 3],
    /// 値の世代（値が変わるたびに進める。チェーンが係数の計算を飛ばしてよいかの目印）。
    gen: u32,
    sample_rate: u32,
    /// リバーブへの送りに掛ける倍率（既定 1）。音源が今までのリバーブの大きさを保つために使う（[`TrackMixer::with_rev_gain`]）。
    rev_gain: f32,
    /// トラックごとの直前の定位（`%pan` の目盛り）と係数（位置が変わったときだけ求め直す）。
    pans: Vec<(f32, Pan)>,
    /// トラックごとの出口の枠（[`NO_OUT`] なら全体へ混ぜる。[`TrackMixer::route_out`]）。
    out_slot: Vec<u8>,
    /// 直前の 1 サンプルで出口の枠へ分けた音（[`TrackMixer::outs`]）。
    outs: [[f32; 2]; MAX_OUTS],
    /// トラックごとのバスへの送りの枠（[`NO_OUT`] なら送らない。[`TrackMixer::route_bus`]）。
    bus_slot: Vec<u8>,
    /// 直前の 1 サンプルでバスへの送りの枠へ分けた音（[`TrackMixer::bus_sends`]。全体の音量の前）。
    bus_sends: [[f32; 2]; BUS_TRACKS],
}

/// 出口につないでいない印（[`TrackMixer`] の `out_slot`）。
const NO_OUT: u8 = u8::MAX;

impl TrackMixer {
    /// `tracks` 本のトラックのミキサーを作る（ここでだけ確保する）。
    pub(crate) fn new(sample_rate: u32, tracks: usize) -> Self {
        let sr = sample_rate.max(1);
        TrackMixer {
            fx: (0..tracks).map(|_| FxChain::standard(sr)).collect(),
            bus_in: vec![[0.0; 2]; tracks.max(BUS_TRACKS)],
            sends: SendBus::standard(sr),
            master_fx: FxChain::master(sr),
            limiter: Limiter::new(sr),
            limiter_on: true,
            rrev: None,
            input: [0.0; 2],
            duck: 0.0,
            duck_attack: false,
            duck_smooth: 0.0,
            duck_coefs: [dsp::CoefCache::NEW; 3],
            gen: 0,
            sample_rate: sr,
            rev_gain: 1.0,
            pans: vec![(8.0, Pan::CENTER); tracks],
            out_slot: vec![NO_OUT; tracks],
            outs: [[0.0; 2]; MAX_OUTS],
            bus_slot: vec![NO_OUT; tracks],
            bus_sends: [[0.0; 2]; BUS_TRACKS],
        }
    }

    /// トラック `track` の音を、全体へ混ぜずに出口の枠 `slot`（0〜7）へ分ける（`None` で全体へ戻す）。
    /// 受け付けたら `true`（ないトラック・範囲の外の枠は `false`）。分けるのはトラックの音（`fader`・パン・
    /// サイドチェインの後、`bus` で送られなかった分）だけで、リバーブ・ディレイ・コーラス・弦の共鳴への送りは
    /// 今までどおり全体へ戻る。全体の音量（`master`）は掛け（つないでも大きさが変わらないように）、マスターの
    /// エフェクト・リミッター・ショットは通らない。
    pub(crate) fn route_out(&mut self, track: usize, slot: Option<u8>) -> bool {
        let Some(s) = self.out_slot.get_mut(track) else {
            return false;
        };
        match slot {
            Some(k) if (k as usize) < MAX_OUTS => *s = k,
            Some(_) => return false,
            None => *s = NO_OUT,
        }
        true
    }

    /// 直前の `process` で出口の枠へ分けた音（`[枠]`、分けていない枠は 0）。
    pub(crate) fn outs(&self) -> &[[f32; 2]] {
        &self.outs
    }

    /// トラック `track` の音を、全体へ混ぜずにバスへの送りの枠 `slot`（0〜31）へ分ける（`None` で全体へ戻す。
    /// `Synth::route_bus`）。受け付けたら `true`。分けるのは出口（[`TrackMixer::route_out`]）と同じトラックの音だが、
    /// 全体の音量（`master`）を掛ける前の音。音源を組み合わせた曲で、曲全体のミキサーのバスへ送るため。
    /// 出口とバスへの送りの両方をつないだトラックは、バスへの送りを先にする。
    pub(crate) fn route_bus(&mut self, track: usize, slot: Option<u8>) -> bool {
        let Some(s) = self.bus_slot.get_mut(track) else {
            return false;
        };
        match slot {
            Some(k) if (k as usize) < BUS_TRACKS => *s = k,
            Some(_) => return false,
            None => *s = NO_OUT,
        }
        true
    }

    /// 直前の `process` でバスへの送りの枠へ分けた音（`[枠]`、分けていない枠は 0）。
    pub(crate) fn bus_sends(&self) -> &[[f32; 2]] {
        &self.bus_sends
    }

    /// リバーブへの送りに倍率 `gain` を掛ける。`%rev` の値はそのままで、戻りの大きさだけを変える。
    /// 共有のリバーブより戻りの大きいリバーブを持っていた音源（`sfx-hd`）が、移す前と同じくらいの
    /// 残響の大きさを保つため。`va` は使わない（1 のまま）。
    #[cfg_attr(not(feature = "sfx-hd"), allow(dead_code))]
    pub(crate) fn with_rev_gain(mut self, gain: f32) -> Self {
        self.rev_gain = gain;
        self
    }

    /// 逆再生リバーブの先読みを `lead_ms` ミリ秒で作る（0 なら作らない。音は 1 サンプルも変わらない）。
    pub(crate) fn with_rrev(mut self, lead_ms: u32) -> Self {
        self.rrev = RrevBank::new(lead_ms, self.sample_rate, self.fx.len());
        self
    }

    /// 値を変えたことを知らせる（次の `process` でチェーンが係数を計算し直す）。
    pub(crate) fn touch(&mut self) {
        self.gen = self.gen.wrapping_add(1);
    }

    /// 曲の頭に戻すとき：残響・遅延線・リミッター・サイドチェインなどの状態を消す。
    pub(crate) fn clear(&mut self) {
        for fx in &mut self.fx {
            fx.clear();
        }
        self.sends.clear();
        self.master_fx.clear();
        self.limiter.clear();
        self.bus_in.fill([0.0; 2]);
        self.outs = [[0.0; 2]; MAX_OUTS];
        self.bus_sends = [[0.0; 2]; BUS_TRACKS];
        self.input = [0.0; 2];
        self.duck = 0.0;
        self.duck_attack = false;
        self.duck_smooth = 0.0;
        if let Some(b) = &mut self.rrev {
            b.reset();
        }
        self.touch();
    }

    /// サイドチェインを沈め始める（キック・ショットを鳴らしたとき）。`duck` を書いたトラックが沈む。
    pub(crate) fn trigger_duck(&mut self) {
        self.duck_attack = true;
    }

    /// 次の `process` で、マスターのチェーンの前に足す音（ショット）。全体の音量（`master`）は通さない
    /// （リミッターの後に足すと、上限まで鳴っている曲で割れる）。
    pub(crate) fn set_input(&mut self, frame: [f32; 2]) {
        self.input = frame;
    }

    /// トラック `i` のチェーンに、使うと知らされたパラメータ `id` のための大きなバッファを作る
    /// （グラニュラー・スタッター・テープストップ。`process` では作らない）。
    pub(crate) fn prepare(&mut self, i: usize, id: usize, value: u32) {
        let sr = self.sample_rate;
        if let Some(fx) = self.fx.get_mut(i) {
            fx.prepare(id, value, sr);
        }
    }

    /// 全部のトラックのチェーンに、大きなバッファを作る（どのトラックで使うか分からないとき）。
    pub(crate) fn prepare_all(&mut self) {
        let sr = self.sample_rate;
        for fx in &mut self.fx {
            fx.prepare_all(sr);
        }
    }

    /// トラック `i` のチェーンが作った大きなバッファのバイト数（ないトラックは 0。確かめ用）。
    #[cfg(test)]
    pub(crate) fn buffer_bytes_of(&self, i: usize) -> usize {
        self.fx.get(i).map_or(0, |f| f.buffer_bytes())
    }

    /// チェーンが作った大きなバッファのバイト数の合計。
    pub(crate) fn buffer_bytes(&self) -> usize {
        self.fx.iter().map(|f| f.buffer_bytes()).sum()
    }

    /// トラック `i` は、入力が 0 のあいだ [`TrackMixer::process_awake`] で飛ばしても、混ぜた音も状態も
    /// 1 ビットも変わらないか。`params` はトラックの値の並び。
    ///
    /// 何のためにあるか：トラックの多い曲では、ほとんどのトラックが休んでいる時間が長い。その分の計算を省く。
    /// 余韻が聞こえないほど小さくなったかは見ず、飛ばしても厳密に同じになる場合だけ `true` にする：
    ///
    /// - かかっているエフェクトが 1 つもない（入力の 0 がそのまま出て、進む状態もない）
    /// - 逆再生リバーブの遅延線がない（入力が 0 でも時刻を進める）
    /// - 弦の共鳴へ送らない（音が 0 でも、応える弦の表は渡す）
    ///
    /// 呼ぶ側は、入力が左右とも 0・エフェクトや送りへの揺れがない・音の頭がないことを確かめる。
    /// 値（[`TrackMixer::touch`]）が変わったら聞き直す。
    pub(crate) fn can_sleep(&self, i: usize, params: &[u32]) -> bool {
        i < BUS_TRACKS
            && self.rrev.is_none()
            && params[param::RESO as usize] == 0
            && self.fx[i].is_bypassed(self.gen, self.sample_rate as f32)
    }

    /// 1 サンプル分を混ぜる（眠らせるトラックなし。[`TrackMixer::process_awake`]）。
    #[inline(always)]
    pub(crate) fn process<'a>(
        &mut self,
        strip: impl FnMut(usize) -> Option<Strip<'a>>,
        synth: &[u32],
        audible: u32,
        bpm: f32,
    ) -> [f32; 2] {
        self.process_awake(0, strip, synth, audible, bpm)
    }

    /// 1 サンプル分を混ぜる。`strip(i)` はトラック `i` の入力（`None` のトラックはミキサーを通さない。`va` の層の
    /// トラックなど）。`synth` は音源全体の値の並び。`audible` のビットが立っていないトラックは、チェーンまで
    /// 通して状態を進めるが鳴らさない。`bpm` はディレイの間隔に使う。
    ///
    /// `asleep` のビットが立っているトラックは、バスで音が届いていなければ `strip` も呼ばずに飛ばす。
    /// [`TrackMixer::can_sleep`] の条件を満たすトラックだけを立てる。
    pub(crate) fn process_awake<'a>(
        &mut self,
        asleep: u32,
        mut strip: impl FnMut(usize) -> Option<Strip<'a>>,
        synth: &[u32],
        audible: u32,
        bpm: f32,
    ) -> [f32; 2] {
        let sr = self.sample_rate as f32;
        let sp = |i: usize| synth[i] as f32;
        let [rel_c, atk_c, smooth_c] = &mut self.duck_coefs;
        let duck_k = rel_c.get(sp(param::DUCK_RELEASE as usize) * 0.01 / 3.0, sr);
        // 沈む速さ(秒)。速すぎると、音量の急な変化が歪みのように聞こえる
        let duck_attack = sp(param::DUCK_ATTACK as usize) / 1000.0;
        if self.duck_attack {
            // キックの直後は、短い時間で沈める
            self.duck += (1.0 - self.duck) * atk_c.get(duck_attack, sr);
            if self.duck > 0.99 {
                self.duck_attack = false;
            }
        }
        // 沈み終わりと戻り始めの角を丸める(折れ曲がる所で音量が急に変わらないように)
        self.duck_smooth +=
            (self.duck - self.duck_smooth) * smooth_c.get(duck_attack * DUCK_SMOOTH_RATIO, sr);
        let n = self.fx.len();
        let mut dry = [0.0f32; 2];
        let (mut rev_in, mut dly_in, mut cho_in) = (0.0f32, 0.0f32, 0.0f32);
        let mut res_in = 0.0f32;
        let mut res_free = 0u128;
        self.bus_in.fill([0.0; 2]);
        self.outs = [[0.0; 2]; MAX_OUTS];
        self.bus_sends = [[0.0; 2]; BUS_TRACKS];
        for i in 0..n {
            if i < BUS_TRACKS && asleep & (1 << i) != 0 && self.bus_in[i] == [0.0; 2] {
                continue;
            }
            let Some(s) = strip(i) else {
                continue;
            };
            let p = s.params;
            let get = |id: usize| p[id] as f32;
            let [mut l, mut r] = s.input;
            // バスで送られてきた音を、このトラックの音と一緒にエフェクトへ通す
            let [bl, br] = self.bus_in[i];
            l += bl;
            r += br;
            // 入口の音量（`trim`）。既定（100）では掛けない（音を 1 サンプルも変えない）
            let trim = p[param::TRIM as usize];
            if trim != 100 {
                let g = trim as f32 / 100.0;
                l *= g;
                r *= g;
            }
            let fp = s.fx.unwrap_or_else(|| Params::new(p)).with_gen(self.gen);
            let [mut l, mut r] = self.fx[i].process(&fp, [l, r], sr);
            // プリフェーダーの送り（`send_pre`）では、送りを `fader` の前の音から取る
            let pre = (p[param::SEND_PRE as usize] == 1).then_some([l, r]);
            // 出口の音量（`fader`）。既定（100）では掛けない
            let fader = p[param::FADER as usize];
            if fader != 100 {
                let g = fader as f32 / 100.0;
                l *= g;
                r *= g;
            }
            if i >= 32 || audible & (1 << i) == 0 {
                if let Some(b) = &mut self.rrev {
                    // 鳴らさないトラックも遅延線は進める（あとで鳴らしたとき古い音が出ないように）
                    b.track(i, [0.0; 5], false, 0.0, 0.0);
                }
                continue;
            }
            let duck = 1.0 - get(param::DUCK as usize) / 100.0 * self.duck_smooth;
            let mut pan = get(param::PAN as usize);
            if s.pan_mod != 0.0 {
                pan = (pan + s.pan_mod * 8.0).clamp(0.0, 16.0);
            }
            // 等パワー（中）とバランス（横）の定位。位置が変わったときだけ係数を求め直す
            let cache = &mut self.pans[i];
            if cache.0 != pan {
                *cache = (pan, Pan::of_track(pan));
            }
            let panner = cache.1;
            let [l, r] = panner.apply([l * duck, r * duck]);
            let mono = match pre {
                // パンとサイドチェインは、プリフェーダーの送りにも掛ける
                Some([pl, pr]) => {
                    let [a, b] = panner.apply([pl * duck, pr * duck]);
                    (a + b) * 0.5
                }
                None => (l + r) * 0.5,
            };
            // `bus` の送り先が自分より後ろのトラックなら、全体へは直接出さずにそこへ送る（帰還はしない）
            let to = p[param::BUS as usize] as usize;
            let (dl, dr) = if to > i + 1 && to <= BUS_TRACKS {
                self.bus_in[to - 1][0] += l;
                self.bus_in[to - 1][1] += r;
                (0.0, 0.0)
            } else {
                (l, r)
            };
            // リバーブ・ディレイへの送り。揺れは深さ 100 で ±50%
            let mut rev = get(param::REV as usize);
            if s.rev_mod != 0.0 {
                rev = (rev + s.rev_mod * 50.0).clamp(0.0, 100.0);
            }
            let mut dly = get(param::DLY as usize);
            if s.dly_mod != 0.0 {
                dly = (dly + s.dly_mod * 50.0).clamp(0.0, 100.0);
            }
            let mut frame = [
                dl,
                dr,
                mono * rev / 100.0 * self.rev_gain,
                mono * dly / 100.0,
                mono * get(param::CHO as usize) / 100.0,
            ];
            if let Some(b) = &mut self.rrev {
                frame = b.track(
                    i,
                    frame,
                    s.onset,
                    get(param::RREV as usize) / 100.0,
                    get(param::RREV_LEN as usize),
                );
            }
            // 弦の共鳴へは常に送る。どの弦が応えるかは呼ぶ側が決める
            let reso = get(param::RESO as usize);
            if reso > 0.0 {
                res_in += mono * reso / 100.0;
                res_free |= s.reso_free;
            }
            let bus = self.bus_slot[i];
            if bus != NO_OUT {
                // 曲全体のミキサーのバスへ：全体へは混ぜず、全体の音量の前の音を送りの枠へ
                let o = &mut self.bus_sends[bus as usize];
                o[0] += frame[0];
                o[1] += frame[1];
            } else {
                match self.out_slot[i] {
                    NO_OUT => {
                        dry[0] += frame[0];
                        dry[1] += frame[1];
                    }
                    k => {
                        // 出口につないだトラック：全体へは混ぜず、出口の枠へ
                        let o = &mut self.outs[k as usize];
                        o[0] += frame[0];
                        o[1] += frame[1];
                    }
                }
            }
            rev_in += frame[2];
            dly_in += frame[3];
            cho_in += frame[4];
        }
        if !self.duck_attack {
            self.duck -= self.duck * duck_k;
        }
        if let Some(b) = &mut self.rrev {
            if b.holds_back() {
                // 逆再生リバーブの遅れを増やした分の間は、後段を進めない（`RrevBank::holds_back`）。
                // ショットは遅延線に入れておく
                b.input(core::mem::take(&mut self.input));
                b.tick();
                return [0.0; 2];
            }
        }
        let params = Params::new(synth).with_gen(self.gen);
        let returns = self.sends.process(
            &params,
            Sends {
                delay: dly_in,
                reverb: rev_in,
                chorus: cho_in,
                resonance: res_in,
                resonance_free: res_free,
            },
            &SendCtx {
                sample_rate: sr,
                bpm,
            },
        );
        let master = sp(param::MASTER as usize) / 100.0 * 0.5;
        let mut mix = returns.mix(dry, master);
        // 出口の音にも全体の音量は掛ける（つないでも、つながないときと同じ大きさで出るように）。マスターの
        // エフェクトとリミッターは通さない
        for o in &mut self.outs {
            o[0] *= master;
            o[1] *= master;
        }
        let mut input = core::mem::take(&mut self.input);
        if let Some(b) = &mut self.rrev {
            // ショットも、トラックと同じだけ遅らせて位置をそろえる。1 フレームの処理が終わったので時刻を進める
            input = b.input(input);
            b.tick();
        }
        if input != [0.0, 0.0] {
            mix[0] += input[0];
            mix[1] += input[1];
        }
        let out = self.master_fx.process(&params, mix, sr);
        if self.limiter_on {
            self.limiter.process(out)
        } else {
            out
        }
    }

    /// 音が遅れて出るサンプル数：マスターのリミッターの先読み（掛けるときだけ）と、逆再生リバーブの先読み。
    pub(crate) fn latency_frames(&self) -> u32 {
        let lim = if self.limiter_on {
            lookahead_frames(self.sample_rate) as u32
        } else {
            0
        };
        lim + self.rrev.as_ref().map_or(0, |b| b.delay_frames())
    }

    /// 最後のリミッターを掛けるか（`Synth::set_master_limiter`）。切り替えるとリミッターの状態を消す。
    pub(crate) fn set_master_limiter(&mut self, on: bool) {
        if self.limiter_on != on {
            self.limiter_on = on;
            self.limiter.clear();
        }
    }

    /// トラックの音が止んだ後に、ミキサーのエフェクトが鳴り続ける長さの見積もり（秒）を `base`（音源の
    /// 余韻の見積もり）に足す。グラニュラー・ディレイ・弦の共鳴・コーラス・フランジャー・リバーブを見る
    /// （足す順も `va` の見積もりと同じにして、曲の長さを 1 サンプルも変えない）。
    pub(crate) fn tail_secs<'a>(
        &self,
        base: f32,
        tracks: impl Iterator<Item = &'a [u32]> + Clone,
        synth: &[u32],
        bpm: f32,
    ) -> f32 {
        let sp = |i: usize| synth[i] as f32;
        let any = |i: usize| tracks.clone().any(|p| p[i] > 0);
        let (rev, dly) = (any(param::REV as usize), any(param::DLY as usize));
        let mut secs = base;
        let grain = tracks
            .clone()
            .filter(|p| p[param::GRAIN as usize] > 0)
            .map(|p| granular::tail_secs(&Params::new(p)))
            .fold(0.0f32, f32::max);
        secs += grain;
        if dly {
            let steps = send::delay_steps(
                sp(param::DLY_STEPS as usize),
                sp(param::DLY_STEPS_R as usize),
                sp(param::DLY_FEEL as usize),
            );
            let step = send::delay_samples(bpm, steps[0].max(steps[1]), self.sample_rate as f32)
                as f32
                / self.sample_rate as f32;
            let fb = sp(param::DLY_FB as usize) / 100.0;
            let repeats = if fb > 0.0 {
                (m::ln(0.001f32) / m::ln(fb)).ceil()
            } else {
                1.0
            };
            secs += step * repeats;
        }
        if any(param::RESO as usize) {
            secs += send::resonance_tail_secs(sp(param::RESO_DECAY as usize));
        }
        if any(param::CHO as usize) {
            secs += Chorus::LONGEST_SECS;
        }
        if any(param::FLANGER as usize) {
            secs += 0.1;
        }
        if rev || dly {
            secs += sp(param::REV_PRE as usize) / 1000.0;
            let size = sp(param::REV_SIZE as usize) / 100.0;
            let kind = synth[param::REV_TYPE as usize];
            if kind == 5 || kind == 6 {
                let comb = send::REVERB_LONGEST_COMB as f32 / 44_100.0;
                let fb = send::reverb_feedback(size);
                secs += 3.0 * comb / -m::log10(fb);
            } else {
                let space = match kind {
                    1 => send::PLATE_SPACE,
                    4 => send::HALL_SPACE,
                    _ => send::ROOM_SPACE,
                };
                secs += (space.rt60)(size) + space.longest_secs();
            }
            secs += sp(param::SHIMMER as usize) / 100.0 * SHIMMER_TAIL_SECS;
            if kind == 3 {
                secs += sp(param::REV_LEN as usize) / 100.0;
            }
        }
        secs
    }
}

/// トラックのミキサーが読むパラメータ（`va` の「どの部品も読まないパラメータはない」の確かめに使う）。
#[cfg(all(test, feature = "va"))]
pub(crate) struct TrackMixerReads;

#[cfg(all(test, feature = "va"))]
impl param::ReadsParams for TrackMixerReads {
    const USES: &'static [usize] = &[
        param::id16(param::SEND_PRE),
        param::id16(param::TRIM),
        param::id16(param::FADER),
        param::id8(param::PAN),
        param::id8(param::BUS),
        param::id8(param::REV),
        param::id8(param::DLY),
        param::id8(param::CHO),
        param::id8(param::DUCK),
        param::id8(param::DUCK_RELEASE),
        param::id8(param::DUCK_ATTACK),
        param::id8(param::MASTER),
        param::id8(param::RREV),
        param::id8(param::RREV_LEN),
        param::id16(param::RESO),
        param::id16(param::RESO_DECAY),
        param::id8(param::DLY_STEPS),
        param::id8(param::DLY_FB),
        param::id8(param::REV_SIZE),
        param::id8(param::REV_PRE),
        param::id8(param::SHIMMER),
        param::id16(param::DLY_STEPS_R),
        param::id16(param::DLY_FEEL),
        param::id16(param::REV_TYPE),
        param::id16(param::REV_LEN),
        param::id8(param::GRAIN),
        param::id8(param::FLANGER),
    ];
}
