//! 拡張音源 `va` の `Synth` の実装（本体のシーケンサーから呼ばれる口）。
//!
//! 何のためにあるか：本体の約束（`Synth` トレイト）に合わせて、トラックの音色・パラメータ・音の高さ・
//! 音量を受け取り、1 フレームずつ音を作る（`next`）。音ごとの鳴らし始めと止め方は `notes.rs`、
//! 1 サンプルの合成は `voice.rs`・`mono.rs`・`poly.rs`。トラックの音を混ぜる（エフェクト・サイドチェイン・パン・センド・
//! 逆再生リバーブ・ショット・マスター）のはトラックのミキサー（`crate::mixer::TrackMixer`）で、`next` は音を作って渡す。
//! `engine/mod.rs` が 1,000 行を超えたので分けた。中身は分ける前と同じ。
//!
//! 約束：どのメソッドも確保しない（`tests/realtime.rs`）。三角関数・指数関数は `m` だけを使う
//! （機種をまたいで同じ音。`tests/va/determinism.rs` のハッシュが見張る）。

use super::*;

impl Synth for VaSynth {
    fn channels(&self) -> usize {
        self.channels.len()
    }

    fn reset(&mut self) {
        self.frames = 0;
        for (c, &s) in self.channels.iter_mut().zip(&self.seeds) {
            // 物理モデルの遅延線は作り直さずに持ち越す（確保しない）
            let mut phys = core::mem::take(&mut c.phys);
            phys.reset();
            *c = Channel::new(s);
            c.imported = self.imported.clone();
            c.phys = phys;
        }
        for (v, info) in self.synth_params.iter_mut().zip(&PARAMS) {
            *v = info.default;
        }
        // トラックのエフェクト・サイドチェイン・センド・マスター・ショットの入力・逆再生リバーブの状態を消す
        self.mixer.clear();
    }

    fn is_unpitched(&self, ch: usize) -> bool {
        // 音の高さを持たない音色（ノイズ・クラップ・ハット・スネア・シンバル）は移調しない
        self.channels
            .get(ch)
            .is_some_and(|c| UNPITCHED_TONES.contains(&c.tone))
    }

    fn prepare_tone(&mut self, tone: u8) {
        // ウェーブテーブルの表は、使う曲だけが作る。`render()` で作らないよう、再生の前に知らせてもらう
        if tone_def(tone).osc.uses_tables() {
            let _ = wavetable::tables();
        }
        // 曲が音色の使い方を知らせていないときだけ：全部のトラックに物理モデルの状態を作っておく
        let class = tone_class(tone);
        if class.is_physical() && !self.tones_known {
            let sr = self.sample_rate;
            for c in &mut self.channels {
                c.phys.prepare(class, sr);
            }
        }
    }

    fn prepare_param(&mut self, ch: usize, param: u16, value: u32) {
        // 大きなバッファの要るエフェクト（グラニュラー・スタッター・テープストップ）は、使うと
        // 知らされたトラックにだけ作る（`render()` では作らない）
        self.mixer.prepare(ch, usize::from(param), value);
    }

    fn set_wave(&mut self, ch: usize, wave: &[i8]) {
        if let Some(c) = self.channels.get_mut(ch) {
            c.wave.set(wave);
        }
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        // 知らせがなかったときの保険：音は正しいが、その 1 回だけ表を作る時間がかかる
        self.prepare_tone(tone);
        if let Some(c) = self.channels.get_mut(ch) {
            if c.tone != tone && (c.stage != Stage::Idle || c.poly.active) {
                // 鳴っている途中で音色を変えると波形が途切れる
                c.joint.splice = Splice::FromZero;
            }
            if c.tone != tone {
                c.sample = None;
                c.drum.timp.clear();
                c.drum.timp_key = u8::MAX;
            }
            c.set_tone(tone);
            // ドラムのフィルターの係数（どのフィルターを何に使うかは `source/drums.rs` の音色ごとの式）。
            // `(フィルター, 周波数 Hz, q_k)` の組。q_k は 2 で共振なし、小さいほど鋭い
            let sr = self.sample_rate;
            let d = &mut c.drum;
            let set = |f: &mut Svf, hz: f32, k: f32| f.set(hz, k, sr);
            match tone {
                // 2 本のバンドパス（低いほうは尾にも使う）
                tone::CLAP => {
                    set(&mut d.filt, 1100.0, 1.0);
                    set(&mut d.filt2, 2400.0, 1.2);
                }
                // 2 本のバンドパスと仕上げのハイパス
                tone::HAT => {
                    set(&mut d.filt, 7500.0, 1.0);
                    set(&mut d.filt2, 10500.0, 1.0);
                    set(&mut d.filt3, 6500.0, 1.4);
                }
                // 響き線：広い帯域（1.5kHz 以上を通し、9kHz より上を丸める）と高い帯域（約 6kHz）
                tone::SNARE => {
                    set(&mut d.filt, 1500.0, 1.4);
                    set(&mut d.filt2, 9000.0, 1.6);
                    set(&mut d.filt3, 6000.0, 1.2);
                }
                // 「どすっ」のノイズを丸めるローパス
                tone::TOM => set(&mut d.filt, 500.0, 1.2),
                // 高い帯域（ハイパス）と低い帯域（バンドパス）
                tone::CYMBAL => {
                    set(&mut d.filt, 6500.0, 1.2);
                    set(&mut d.filt2, 3500.0, 1.4);
                }
                // 2 段のハイパスと、撥の当たりのバンドパス
                tone::RIDE => {
                    set(&mut d.filt, 6000.0, 1.2);
                    set(&mut d.filt2, 6000.0, 1.4);
                    set(&mut d.filt3, 9000.0, 1.0);
                }
                // ビーターの音（バンドパス）
                tone::KICK => set(&mut d.filt, 4000.0, 1.0),
                // クリックは高域だけ
                tone::RIM => set(&mut d.filt, 2500.0, 1.4),
                // バンドパスと低域を切るハイパス
                tone::COWBELL => {
                    set(&mut d.filt, 1000.0, 0.8);
                    set(&mut d.filt2, 400.0, 1.4);
                }
                tone::SHAKER => {
                    set(&mut d.filt, 7000.0, 0.9);
                    set(&mut d.filt2, 4500.0, 1.4);
                }
                tone::TAMBOURINE => {
                    set(&mut d.filt, 8500.0, 1.0);
                    set(&mut d.filt2, 5000.0, 1.4);
                }
                _ => {}
            }
        }
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        self.write_param(ch, usize::from(param), value);
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        self.read_param(ch, usize::from(param))
    }

    fn set_param_hi(&mut self, ch: usize, param: u8, value: u32) {
        self.write_param(
            ch,
            usize::from(pikopiko_runtime::PARAM_PAGE) + usize::from(param),
            value,
        );
    }

    fn param_hi(&self, ch: usize, param: u8) -> Option<u32> {
        self.read_param(
            ch,
            usize::from(pikopiko_runtime::PARAM_PAGE) + usize::from(param),
        )
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        if let Some((keys, n)) = self.layer_keys(ch, &[key], vel, false, false) {
            self.play_keys(ch, &keys[..n], vel, false, false);
        }
    }

    fn chord_on(&mut self, ch: usize, keys: &[u8], vel: u8, legato: bool) {
        if let Some((k, n)) = self.layer_keys(ch, keys, vel, legato, true) {
            self.play_chord(ch, &k[..n], vel, legato);
        }
    }

    fn note_off(&mut self, ch: usize) {
        if !self.layer_note_off(ch) {
            self.note_off_now(ch);
        }
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        let sr = self.sample_rate;
        if let Some(c) = self.channels.get_mut(ch) {
            let target = Self::layer_pitch(c, cents_q8);
            c.set_pitch_target(target, sr);
        }
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if let Some(c) = self.channels.get_mut(ch) {
            if c.stage != Stage::Idle || c.poly.active {
                c.vel = vel;
            }
        }
    }

    fn set_tempo(&mut self, bpm_milli: u32) {
        if bpm_milli > 0 {
            self.bpm = bpm_milli as f32 / 1000.0;
        }
    }

    fn shot_duck(&mut self) {
        // キックの音色（`@5`・`@11`）を鳴らしたときと同じに沈める
        self.mixer.trigger_duck();
    }

    fn mix_input(&mut self, frame: [f32; 2]) -> bool {
        // ショットは全体の音量（master）を通さず、重低音・歪み・リミッターの前に足す
        // （リミッターの後に足すと、上限まで鳴っている曲で割れる）
        self.mixer.set_input(frame);
        true
    }

    fn tail_frames(&self) -> u32 {
        // 先読みのリミッターの遅れの分も鳴らして、最後の音を出し切る
        (self.tail_secs() * self.sample_rate) as u32 + self.latency_frames()
    }

    fn set_master_limiter(&mut self, on: bool) {
        self.mixer.set_master_limiter(on);
    }

    fn route_out(&mut self, track: usize, slot: Option<u8>) -> bool {
        self.mixer.route_out(track, slot)
    }

    fn outs(&self) -> &[[f32; 2]] {
        self.mixer.outs()
    }

    fn route_bus(&mut self, track: usize, slot: Option<u8>) -> bool {
        self.mixer.route_bus(track, slot)
    }

    fn bus_sends(&self) -> &[[f32; 2]] {
        self.mixer.bus_sends()
    }

    fn latency_frames(&self) -> u32 {
        self.mixer.latency_frames()
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        self.frames = self.frames.wrapping_add(1);
        let sr = self.sample_rate;
        let bpm = self.bpm;
        let smoothing = self.smoothing();
        let has_layers = self.has_layers;
        if has_layers {
            // 層のトラックを先に鳴らして、親の層の入力に足す（`layer.rs`）
            self.run_layers(&smoothing);
        }
        // 1. トラックごとの音を作る（音源の仕事）。混ぜるのはトラックのミキサー（2.）
        for (i, c) in self.channels.iter_mut().enumerate() {
            let slot = &mut self.strip_in[i];
            if has_layers {
                let lay_of = c.raw(param::LAY_OF) as usize;
                if lay_of > 0 && lay_of - 1 < i {
                    // 層のトラックは `run_layers` で鳴らした（エフェクト・センドは親のものを使う）
                    slot.skip = true;
                    continue;
                }
            }
            slot.skip = false;
            let [mut l, mut r] = Self::track_frame(c, sr, bpm, &smoothing);
            if has_layers {
                // 層の音は表情を掛けた後に足す（層ごとに表情を掛けてある）
                let [a, b] = self.layer_in[i];
                l += a;
                r += b;
            }
            slot.input = [l, r];
            slot.onset = std::mem::take(&mut c.rrev_onset);
        }
        // 2. トラックのミキサーで混ぜる。LFO・スロットの揺れと、弦の共鳴に応える弦をトラックごとに渡す
        let (channels, strip_in, samples) = (&self.channels, &self.strip_in, &self.samples);
        self.mixer.process(
            |i| {
                let slot = strip_in[i];
                if slot.skip {
                    return None;
                }
                let c = &channels[i];
                let sway = Sway::of(c);
                Some(strip_for(c, slot, &sway, bpm, samples, || grain_voices(c)))
            },
            &self.synth_params,
            audible,
            bpm,
        )
    }

    fn next_block(&mut self, audible: u32, out: &mut [[f32; 2]]) {
        self.render_block(audible, None, out);
    }

    fn next_block_with(&mut self, audible: u32, input: &[[f32; 2]], out: &mut [[f32; 2]]) {
        self.render_block(audible, Some(input), out);
    }
}

impl VaSynth {
    /// 1 フレームぶんの、なめらかにつなぐ係数（`next` と `render_block` が同じ値を使う）。
    pub(super) fn smoothing(&self) -> Smoothing {
        let sr = self.sample_rate;
        Smoothing {
            declick: dsp::coef(DECLICK_SECS, sr),
            lfo: dsp::coef(LFO_SLEW_SECS, sr),
            expr: dsp::coef(EXPR_SLEW_SECS, sr),
        }
    }

    /// 1 トラックの 1 フレームの音：音程を進め、声を作り、表情（`expr`）の音量を掛ける（層の音を足す前）。
    /// 表情はエフェクトの前に掛ける（弱く弾けば `tdrive` の歪みも浅くなる）。既定（100）では係数が 1 のままなので
    /// 掛けない（音を 1 サンプルも変えない）。
    #[inline(always)]
    pub(super) fn track_frame(c: &mut Channel, sr: f32, bpm: f32, k: &Smoothing) -> [f32; 2] {
        c.advance_pitch();
        let [mut l, mut r] = Self::voice(c, sr, bpm, k);
        Self::expr_step(c, k);
        if c.expr_gain != 1.0 {
            l *= c.expr_gain;
            r *= c.expr_gain;
        }
        [l, r]
    }
}

/// トラックのミキサーへ渡す、LFO・スロットの揺れの行き先（[`Sway`] の並び）。
const SWAY_DESTS: [usize; 8] = [
    LFO_EQ_FREQ,
    LFO_DRIVE,
    LFO_GR_POS,
    LFO_GR_SIZE,
    LFO_GRAIN,
    LFO_PAN,
    LFO_REV,
    LFO_DLY,
];

/// トラックのミキサーがフレームごとに読む、トラックの動く値：LFO・スロットの揺れ（ミキサーの行き先の分）、
/// 鳴らしている音の高さ（グラニュラー）、共鳴に応える弦。
///
/// 何のためにあるか：[`VaSynth::render_block`] はトラックごとに何フレームかまとめて音を作ってからミキサーに
/// 渡すので、ミキサーが読むときにはトラックの状態がブロックの終わりまで進んでいる。フレームごとの値をここに
/// 写しておけば、1 フレームずつ作る `next` と同じ値をミキサーに渡せる。`next` も同じ形を通す（同じ式で同じ値）。
#[derive(Clone, Copy, Default)]
pub(super) struct Sway {
    /// 揺れがあるか（ビット k が `SWAY_DESTS[k]`）。
    on: u8,
    /// 揺れの値（`SWAY_DESTS` の並び。`Mods::sum` をそのまま写す）。
    sum: [f32; 8],
    /// 鳴らしている音の高さ（Hz、`Channel::freq`）。
    freq: f32,
    /// 共鳴に応える弦（`reso` が 0 なら 0）。
    reso_free: u128,
}

impl Sway {
    /// トラック `c` の今の値を写す。
    #[inline(always)]
    pub(super) fn of(c: &Channel) -> Sway {
        let mut s = Sway {
            freq: c.freq,
            ..Sway::default()
        };
        for (k, &d) in SWAY_DESTS.iter().enumerate() {
            if c.mods.has(d) {
                s.on |= 1 << k;
            }
            s.sum[k] = c.mods.sum[d];
        }
        // 共鳴に応える弦は、ダンパーが上がっている弦（ペダルを踏んでいれば全部、そうでなければ鍵を押さえている弦）
        s.reso_free = if c.raw(param::RESO) == 0 {
            0
        } else if c.poly.pedal {
            send::ALL_FREE
        } else {
            c.held_strings()
        };
        s
    }

    /// どの行き先にも揺れがないか。
    #[inline(always)]
    pub(super) fn is_still(&self) -> bool {
        self.on == 0
    }

    /// 行き先 `dest`（`SWAY_DESTS` の 1 つ）に揺れがあるか。
    #[inline(always)]
    fn has(&self, dest: usize) -> bool {
        SWAY_DESTS
            .iter()
            .position(|&d| d == dest)
            .is_some_and(|k| self.on & (1 << k) != 0)
    }

    /// 行き先 `dest` の揺れの値（`Mods::sum` のまま。揺れがあるかは見ない）。
    #[inline(always)]
    fn sum(&self, dest: usize) -> f32 {
        SWAY_DESTS
            .iter()
            .position(|&d| d == dest)
            .map_or(0.0, |k| self.sum[k])
    }

    /// 行き先 `dest` の揺れ（揺れがなければ 0）。
    #[inline(always)]
    fn get(&self, dest: usize) -> f32 {
        if self.has(dest) {
            self.sum(dest)
        } else {
            0.0
        }
    }
}

/// トラック `c` をミキサーへ渡す形にする。`slot` は音源の作った音、`sway` はそのフレームの動く値。
/// `voices` は鳴っている音の高さ（`gr_voices` を使うときだけ呼ぶ）。
#[inline(always)]
pub(super) fn strip_for<'a>(
    c: &'a Channel,
    slot: StripIn,
    sway: &Sway,
    bpm: f32,
    samples: &'a [Option<DrumSample>; SAMPLE_SLOTS],
    voices: impl FnOnce() -> ([f32; 8], usize),
) -> Strip<'a> {
    let mut fp = Params::new(&c.params);
    if sway.has(LFO_EQ_FREQ) {
        // ワウ：LFO で EQ の 1 バンド目の周波数を揺らす（`cutoff` と同じ ±64）
        fp = fp.with_eq_freq_mod(sway.sum(LFO_EQ_FREQ) * 64.0);
    }
    if sway.has(LFO_DRIVE) {
        // 歪みの量を LFO・スロットで動かす（深さ 100 で ±50）
        fp = fp.with_drive_mod(sway.sum(LFO_DRIVE) * 50.0);
    }
    if sway.has(LFO_GR_POS) || sway.has(LFO_GR_SIZE) || sway.has(LFO_GRAIN) {
        // グラニュラーの読む位置・粒の長さ・かかり具合を LFO・スロットで動かす
        fp = fp.with_grain_mod([
            sway.sum(LFO_GR_POS) * 50.0,
            sway.sum(LFO_GR_SIZE),
            sway.sum(LFO_GRAIN) * 50.0,
        ]);
    }
    if c.raw(param::GRAIN) > 0
        || c.raw(param::HARM) > 0
        || c.raw(param::STUT) > 0
        || c.raw(param::COMB) > 0
    {
        // グラニュラーは拍（`gr_sync`）と鳴らしている音の高さ（`gr_track`）、コムは音の高さ（`comb_track`）を読む
        fp = fp.with_grain_ctx(bpm, sway.freq);
        let src = c.raw(param::GR_SRC) as usize;
        if src > 0 {
            // 録音から粒を読む（`#sample` のスロット番号 + 1。空なら粒は鳴らない）
            fp = fp.with_grain_src(
                samples
                    .get(src - 1)
                    .and_then(|s| s.as_ref())
                    .map(DrumSample::grain_source),
            );
        }
        if c.raw(param::GR_VOICES) > 0 {
            let (hz, n) = voices();
            fp = fp.with_chord_hz(hz, n);
        }
    }
    Strip {
        input: slot.input,
        params: &c.params,
        fx: Some(fp),
        pan_mod: sway.get(LFO_PAN),
        rev_mod: sway.get(LFO_REV),
        dly_mod: sway.get(LFO_DLY),
        onset: slot.onset,
        reso_free: sway.reso_free,
    }
}

/// トラック 1 本ぶんの、音源の作った音（`next` の 1. で書き、2. でトラックのミキサーへ渡す）。
#[derive(Clone, Copy, Default)]
pub(super) struct StripIn {
    /// 表情と層を足した音（左右）。
    pub(super) input: [f32; 2],
    /// このフレームで音の頭が来たか（逆再生リバーブ）。
    pub(super) onset: bool,
    /// 層のトラック（ミキサーを通さない）か。
    pub(super) skip: bool,
}

#[cfg(test)]
mod prepare_tests {
    use super::*;

    fn synth_for(src: &str) -> (VaSynth, usize) {
        let (song, diags) = crate::synth::compile(src);
        assert!(diags.is_empty(), "{diags:?}");
        let song = song.unwrap();
        let n = song.tracks.len();
        (VaSynth::new(song.primary_synth(), 48_000, n), n)
    }

    /// 大きなバッファの要るエフェクトは、曲の中で使うトラックにだけ作る。
    #[test]
    fn big_buffers_only_on_tracks_that_use_them() {
        let (s, n) = synth_for(
            "#synth va\nA @1 o4 c\nB @1 %grain=50 o4 c\nC @1 %stut=8 %tstop=50 o4 c\nD @1 %grain=0 o4 c\n",
        );
        assert_eq!(n, 4);
        let bytes: Vec<usize> = (0..n).map(|i| s.mixer.buffer_bytes_of(i)).collect();
        assert_eq!(bytes[0], 0);
        assert!(bytes[1] > 1_000_000, "{bytes:?}");
        assert!(bytes[2] > 1_000_000, "{bytes:?}");
        assert_eq!(bytes[3], 0, "0 にしかしないトラックには作らない");
    }

    /// 曲の知らせがない使い方（音源を直接作る）では、全部のトラックに作る。知らせを受けたら
    /// そのトラックに作る（`Synth::prepare_param`）。
    #[test]
    fn without_song_info_every_track_gets_buffers() {
        let all = VaSynth::new(&SynthConfig::default(), 48_000, 3);
        assert!((0..3).all(|i| all.mixer.buffer_bytes_of(i) > 2_000_000));
        let (mut s, _) = synth_for("#synth va\nA @1 o4 c\n");
        assert_eq!(s.mixer.buffer_bytes_of(0), 0);
        s.prepare_param(0, u16::from(param::GRAIN), 100);
        assert!(s.mixer.buffer_bytes_of(0) > 1_000_000);
    }
}

#[cfg(test)]
mod poly_lfo_tests {
    use super::*;

    /// ポリフォニックで `lfo_key` 1 の LFO は音ごとに持つ：新しい音を弾いても、鳴っている音の LFO は
    /// 頭に戻らず続き、新しい音の LFO は頭から始まる。
    #[test]
    fn keyed_lfo_is_per_voice_in_poly() {
        check_keyed_lfo(&[(u16::from(param::LFO_DEPTH), 50)]);
        // 深さ 0 でも、スロットのソースに選んでいれば音ごとに持つ
        check_keyed_lfo(&[
            (u16::from(param::LFO_DEPTH), 0),
            (param::MOD1_SRC, 1),
            (param::MOD1_DST, 1),
            (param::MOD1_AMT, 100),
        ]);
    }

    fn check_keyed_lfo(extra: &[(u16, u32)]) {
        let mut s = VaSynth::new(&SynthConfig::default(), 48_000, 1);
        s.set_tone(0, 1);
        let base = [param::POLY, param::LFO_KEY, param::LFO_RATE].map(u16::from);
        for &(id, v) in [(base[0], 1), (base[1], 1), (base[2], 50)]
            .iter()
            .chain(extra)
        {
            pikopiko_runtime::set_param_id(&mut s, 0, id, v);
        }
        s.chord_on(0, &[60], 15, false);
        for _ in 0..7_000 {
            s.next(u32::MAX);
        }
        let held = |s: &VaSynth| {
            s.channels[0]
                .poly
                .voices
                .iter()
                .find(|v| v.gate && v.key == 60)
                .map(|v| v.lfo_value[0])
                .unwrap()
        };
        let before = held(&s);
        assert!(before.abs() > 0.1, "{before}");
        s.chord_on(0, &[60, 67], 15, true);
        s.next(u32::MAX);
        let after = held(&s);
        // 1 サンプルぶんしか進まない（頭に戻れば 0 に近くなる）
        assert!((after - before).abs() < 0.01, "{before} → {after}");
        let fresh = s.channels[0]
            .poly
            .voices
            .iter()
            .find(|v| v.gate && v.key == 67)
            .map(|v| v.lfo_value[0])
            .unwrap();
        assert!(fresh.abs() < 0.01, "{fresh}");
    }
}
