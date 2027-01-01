//! 何フレームかをまとめて作る [`VaSynth::render_block`]（`Synth::next_block` の中身）。
//!
//! 何のためにあるか：`next` は 1 フレームごとに全部のトラックの状態（パラメータ・音ごとの声・フィルター）を
//! 渡り歩くので、トラックが多い曲ではそれがキャッシュに載りきらず、読むたびに外れる。ここではトラックごとに
//! ブロックのフレームをまとめて作り（そのトラックの状態がキャッシュに載ったまま）、できた音とミキサーが読む
//! 動く値（[`Sway`]）をフレームごとに写しておき、そのあとでフレームごとにトラックのミキサーで混ぜる。
//!
//! 守っている約束：結果は `next` を同じ回数続けて呼んだときとビット単位で同じ。成り立つ理由は、
//! (1) トラックの音（`track_frame`）はそのトラックの状態だけから作り、ほかのトラックを読まない、
//! (2) ミキサーがトラックから読む値はフレームごとに写して渡す、(3) ブロックの間はイベントが来ない
//! （`Synth::next_block` の約束）ので、パラメータ・音色・テンポは変わらない、の 3 つ。トラックどうしが
//! つながる層（`lay_of`）と、鳴っている音の高さを全部読む `gr_voices` を使う曲は、写す値が足りないので
//! `next` を続けて呼ぶ。曲の中の録音（ショット）は、`mix_input` と同じくフレームごとにミキサーへ渡してから混ぜる。
//! 作業用の置き場は作るときに確保し、ここでは確保しない（`tests/realtime.rs`）。
//!
//! 休んでいるトラックは眠らせる：トラックの多い曲では、ほとんどのトラックが休符や出番待ちの時間が長い。
//! 音が 0 で時間とともに変わる値もないトラック（[`Channel::is_resting`]）は、ブロックの 1 フレーム目だけを
//! ふつうに作り、残りは LFO の位相など時間で進む状態だけを進める（[`VaSynth::rest`]）。ミキサーも、
//! 飛ばして厳密に同じになるトラック（`TrackMixer::can_sleep`）は飛ばす。余韻が小さくなったから切る、という
//! 判断はしない（エフェクトの余韻があるトラックは眠らせない）ので、音は 1 ビットも変わらない。

use super::synth_impl::{strip_for, StripIn, Sway};
use super::*;

/// 1 回にまとめるフレームの数の上限（これより長いブロックは分けて作る）。置き場の大きさを決める。
pub(super) const BLOCK: usize = 128;

/// [`VaSynth::render_block`] の作業用の置き場（トラック × [`BLOCK`] フレーム。作るときに確保する）。
pub(super) struct BlockBuf {
    /// 音源の作った音（`[トラック × BLOCK + フレーム]`）。
    input: Vec<StripIn>,
    /// ミキサーが読む動く値（並びは `input` と同じ）。
    sway: Vec<Sway>,
}

impl BlockBuf {
    pub(super) fn new(channels: usize) -> Self {
        BlockBuf {
            input: vec![StripIn::default(); channels * BLOCK],
            sway: vec![Sway::default(); channels * BLOCK],
        }
    }
}

/// ミキサーへ渡しても何も起こさないフレームか：音が 0・音の頭がない・エフェクトや送りへの揺れがない。
#[inline(always)]
fn is_blank(input: &StripIn, sway: &Sway) -> bool {
    input.input == [0.0; 2] && !input.onset && sway.is_still()
}

impl VaSynth {
    /// `out` の長さのフレームを作る（`Synth::next_block`・`next_block_with`）。`input` はフレームごとに
    /// ミキサーへ足す音（ショット。`mix_input` で渡す音）で、長さは `out` と同じ。フレームごとに `mix_input` と
    /// `next` を続けて呼んだときとビット単位で同じ。
    pub(super) fn render_block(
        &mut self,
        audible: u32,
        input: Option<&[[f32; 2]]>,
        out: &mut [[f32; 2]],
    ) {
        if out.len() <= 1 || !self.can_block() {
            for (i, o) in out.iter_mut().enumerate() {
                if let Some(x) = input {
                    self.mixer.set_input(x[i]);
                }
                *o = self.next(audible);
            }
            return;
        }
        for (k, part) in out.chunks_mut(BLOCK).enumerate() {
            let input = input.map(|x| &x[k * BLOCK..k * BLOCK + part.len()]);
            self.render_part(audible, input, part);
        }
    }

    /// まとめて作れる曲か：層のトラックがなく、`gr_voices` を使うトラックもない。
    fn can_block(&self) -> bool {
        !self.has_layers
            && self.channels.iter().all(|c| {
                c.raw(param::GR_VOICES) == 0
                    || (c.raw(param::GRAIN) == 0
                        && c.raw(param::HARM) == 0
                        && c.raw(param::STUT) == 0)
            })
    }

    /// 休んでいるトラック（[`Channel::is_resting`]）を `frames` フレーム（1 以上）進める。音は作らない。
    ///
    /// `track_frame` を同じ回数呼んだときと同じ状態になる：進むのは LFO と、前の音程の変化からの数えだけ。
    /// LFO は、値が前の値によらない波形なら位相だけを進め、最後のフレームでだけ値を求める。`c.mods` は次の
    /// フレームの頭で作り直すので触らない。
    fn rest(c: &mut Channel, sr: f32, bpm: f32, k: &Smoothing, frames: usize) {
        c.pitch_glide.since = c.pitch_glide.since.saturating_add(frames as u32);
        // 1 フレーム目で滑り終えたときのために、止まっているときの値にする
        c.glide_k = 1.0;
        c.bow.dip_w = 0.0;
        let pv = ParamView::of::<ModMatrix>(&c.params);
        let lfos = [
            (&mut c.lfo, &mut c.lfo_value),
            (&mut c.lfo2, &mut c.lfo2_value),
        ];
        for (n, (lfo, value)) in lfos.into_iter().enumerate() {
            let needed = Self::lfo_needed(pv, n);
            *value = Self::run_lfo_for(lfo, *value, pv, &LFOS[n], sr, bpm, k, needed, frames);
        }
    }

    /// [`BLOCK`] フレーム以下をまとめて作る。
    fn render_part(&mut self, audible: u32, input: Option<&[[f32; 2]]>, out: &mut [[f32; 2]]) {
        let n = out.len();
        let sr = self.sample_rate;
        let bpm = self.bpm;
        let smoothing = self.smoothing();
        // 休んでいてミキサーを通さなくてよいトラック（ビット = トラック）
        let mut asleep = 0u32;
        // 1. トラックごとに、ブロックのフレームを続けて作る（`next` の 1. と同じ式）
        for (i, c) in self.channels.iter_mut().enumerate() {
            let base = i * BLOCK;
            let inputs = &mut self.block.input[base..base + n];
            let sways = &mut self.block.sway[base..base + n];
            for f in 0..n {
                if f == 1 && c.is_resting() && is_blank(&inputs[0], &sways[0]) {
                    // 休んでいるトラック：残りのフレームも同じ 0 の音なので、時間で進む状態だけを進める
                    Self::rest(c, sr, bpm, &smoothing, n - 1);
                    inputs[1..].fill(StripIn::default());
                    let still = sways[0];
                    sways[1..].fill(still);
                    break;
                }
                let input = Self::track_frame(c, sr, bpm, &smoothing);
                inputs[f] = StripIn {
                    input,
                    onset: std::mem::take(&mut c.rrev_onset),
                    skip: false,
                };
                // ミキサーは `next` ではこのフレームのトラックの状態を読むので、その値を写しておく
                sways[f] = Sway::of(c);
            }
            if self.mixer.can_sleep(i, &c.params)
                && inputs.iter().zip(sways.iter()).all(|(i, s)| is_blank(i, s))
            {
                asleep |= 1 << i;
            }
        }
        // 2. フレームごとにトラックのミキサーで混ぜる（`next` の 2. と同じ）
        for (f, o) in out.iter_mut().enumerate() {
            self.frames = self.frames.wrapping_add(1);
            if let Some(x) = input {
                // ショットは全体の音量を通さず、仕上げの前に足す（`mix_input` と同じ）
                self.mixer.set_input(x[f]);
            }
            let (channels, block, samples) = (&self.channels, &self.block, &self.samples);
            *o = self.mixer.process_awake(
                asleep,
                |i| {
                    let k = i * BLOCK + f;
                    let c = &channels[i];
                    // `gr_voices` を使うトラックはない（`can_block`）ので、鳴っている音の高さは読まない
                    Some(strip_for(
                        c,
                        block.input[k],
                        &block.sway[k],
                        bpm,
                        samples,
                        || grain_voices(c),
                    ))
                },
                &self.synth_params,
                audible,
                bpm,
            );
        }
    }
}
