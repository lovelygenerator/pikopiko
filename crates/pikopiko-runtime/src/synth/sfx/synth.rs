//! マイコンでも動く `sfx` の音源 [`SfxSynth`]（イベント列バイナリの `#synth sfx` の曲を鳴らす）。

use super::channel::{fade_frames, pan_gains, SfxChannel, MAX_TAIL_SECS};
use super::params::id;
use crate::Synth;

/// One-shot retro sound effects (`#synth sfx`) on a microcontroller: plays event-stream binaries of `sfx` songs with `Sequencer`. `N` is the number of tracks it can hold; no heap.
///
/// 効果音音源 `sfx` を、マイコン（`no_std`・ヒープなし）でイベント列バイナリから鳴らす音源。
///
/// 何のためにあるか：`pikopiko build` で `#synth sfx` の曲をバイナリにすると、音色は `TONE`（`@n`）、パラメータは
/// `PARAM`（`%名前`。番号は合成エンジンの [`id`] の順）として入る。それを [`crate::binary::Sequencer`] で
/// 鳴らすために、合成エンジンを [`Synth`] にしたもの。効果音をその場で合成するので、前もって音にした波形を
/// フラッシュに置かなくてよい。
///
/// 約束：
/// - `N` は持てるトラックの数（`new` の `channels` は `N` までに丸める）。状態は 1 トラックあたり約 4.6KB
///   （合成エンジンの音を 2 つ。鳴らし直すときに前の音を絞るため）で、`N` 本分をまとめて持つ。PC の音源は
///   トラック 8 本までなので、`N` は曲のトラック数（8 以下）にすれば足りる。
/// - トラックの音の作り方は PC の音源と同じ部品（[`SfxChannel`]）で、パンは PC のトラックのミキサーと同じ
///   係数（[`super::PAN_GAINS`]）。PC の `Player` で鳴らした音と、PC のリミッターが効かない大きさならサンプル
///   単位で同じになる（`pikopiko` の試験が見張る）。PC だけのトラックのミキサーの値（`trim`・`fader`・`comp`・
///   `rev` などの合成エンジンの一覧の後ろの番号）は読み飛ばす（`build` が W0122 で知らせる）。
/// - 曲の終わりで鳴っている効果音は最後まで鳴らす（[`Synth::tail_frames`]、最大 10 秒）。
/// - どのメソッドも確保しない。
///
/// ```
/// use pikopiko_runtime::synth::sfx::SfxSynth;
/// use pikopiko_runtime::Synth;
/// let mut s = SfxSynth::<2>::new(22_050, 2);
/// s.set_tone(0, 1); // @1 レーザー
/// s.note_on(0, 60, 15);
/// let frame = s.next(u32::MAX);
/// assert!(frame[0].is_finite());
/// ```
#[derive(Clone, Debug)]
pub struct SfxSynth<const N: usize> {
    sample_rate: u32,
    fade_len: u32,
    /// 使うトラックの数（`N` 以下）。
    used: usize,
    channels: [SfxChannel; N],
}

impl<const N: usize> SfxSynth<N> {
    /// `channels` トラック（`N` までに丸める）を、サンプルレート `sample_rate` Hz で作る。
    pub fn new(sample_rate: u32, channels: usize) -> Self {
        let sample_rate = sample_rate.max(1);
        SfxSynth {
            sample_rate,
            fade_len: fade_frames(sample_rate),
            used: channels.min(N),
            channels: [const { SfxChannel::new() }; N],
        }
    }

    /// トラック `ch` の状態（範囲の外は `None`）。
    pub fn channel(&self, ch: usize) -> Option<&SfxChannel> {
        self.channels[..self.used].get(ch)
    }

    fn ch(&mut self, ch: usize) -> Option<&mut SfxChannel> {
        self.channels[..self.used].get_mut(ch)
    }
}

impl<const N: usize> Synth for SfxSynth<N> {
    fn channels(&self) -> usize {
        self.used
    }

    fn reset(&mut self) {
        for c in &mut self.channels {
            c.reset();
        }
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        if let Some(c) = self.ch(ch) {
            c.set_tone(tone);
        }
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        // 合成エンジンの一覧の後ろ（PC のトラックのミキサーの値）は持たないので読み飛ばす
        if let Some(c) = self.ch(ch) {
            c.set_param(usize::from(param), value);
        }
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        let i = usize::from(param);
        if i >= id::COUNT {
            return None;
        }
        self.channel(ch).map(|c| u32::from(c.params().get(i)))
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        let (sr, fade) = (self.sample_rate, self.fade_len);
        if let Some(c) = self.ch(ch) {
            c.note_on(key, vel, sr, fade);
        }
    }

    fn note_off(&mut self, _ch: usize) {
        // ワンショット：音符が終わっても効果音は最後まで鳴らす
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if let Some(c) = self.ch(ch) {
            c.set_volume(vel);
        }
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        if let Some(c) = self.ch(ch) {
            c.set_pitch(cents_q8);
        }
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        let fade = self.fade_len;
        let (mut l, mut r) = (0.0f32, 0.0f32);
        // 足す順（トラックの順）と計算は PC のトラックのミキサーと同じ（浮動小数点の丸めまでそろえる）
        for (i, c) in self.channels[..self.used].iter_mut().enumerate() {
            let s = c.next_sample(fade);
            // 鳴らさないトラックも状態は進める（PC と同じ）
            if i >= 32 || audible & (1 << i) == 0 {
                continue;
            }
            let [gl, gr] = pan_gains(c.pan());
            l += s * gl;
            r += s * gr;
        }
        [l, r]
    }

    fn next_tracks(&mut self, audible: u32, out: &mut [[f32; 2]]) -> bool {
        // `next` と同じ音を、パンを掛けたまま混ぜずにトラックごとに出す
        let fade = self.fade_len;
        for (i, (c, o)) in self.channels[..self.used]
            .iter_mut()
            .zip(out.iter_mut())
            .enumerate()
        {
            let s = c.next_sample(fade);
            *o = if i >= 32 || audible & (1 << i) == 0 {
                [0.0, 0.0]
            } else {
                let [gl, gr] = pan_gains(c.pan());
                [s * gl, s * gr]
            };
        }
        true
    }

    /// 曲の終わりで鳴っている効果音が鳴り終わるまで（最大 [`MAX_TAIL_SECS`] 秒）。
    fn tail_frames(&self) -> u32 {
        let longest = self.channels[..self.used]
            .iter()
            .map(SfxChannel::remaining)
            .max()
            .unwrap_or(0);
        longest.min(self.sample_rate.saturating_mul(MAX_TAIL_SECS))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::size_of;

    /// 状態の大きさはトラックの数に比例する（取扱説明書と C の口の文書に書いた目安：1 トラック約 4.6KB）。
    #[test]
    fn state_grows_with_the_tracks() {
        let one = size_of::<SfxChannel>();
        assert!(one <= 4_800, "{one}");
        assert!(size_of::<SfxSynth<8>>() <= 8 * one + 32);
        assert!(size_of::<SfxSynth<1>>() <= one + 32);
    }

    /// 合成エンジンの一覧の後ろ（PC のトラックのミキサーの値）は読み飛ばし、`param` も知らない。
    #[test]
    fn mixer_params_are_ignored() {
        let mut s = SfxSynth::<1>::new(22_050, 1);
        let before = *s.channel(0).unwrap().params();
        s.set_param(0, id::COUNT as u8, 50);
        assert_eq!(s.channel(0).unwrap().params(), &before);
        assert_eq!(s.param(0, id::COUNT as u8), None);
        s.set_param(0, id::PAN as u8, 3);
        assert_eq!(s.param(0, id::PAN as u8), Some(3));
        // 範囲の外のトラックには何もしない
        s.set_param(1, id::PAN as u8, 3);
        assert_eq!(s.param(1, id::PAN as u8), None);
    }

    /// パンは表の係数で左右に振り、鳴らさないトラックは混ぜない。`next_tracks` の和は `next` と同じ。
    #[test]
    fn pan_mask_and_tracks() {
        let make = || {
            let mut s = SfxSynth::<2>::new(22_050, 2);
            s.set_tone(0, 7);
            s.set_tone(1, 7);
            s.set_param(0, id::PAN as u8, 0);
            s.set_param(1, id::PAN as u8, 12);
            s.note_on(0, 60, 15);
            s.note_on(1, 67, 10);
            s
        };
        let (mut a, mut b, mut c) = (make(), make(), make());
        let mut tracks = [[0.0f32; 2]; 2];
        let mut heard = false;
        for _ in 0..2_000 {
            let [l, r] = a.next(u32::MAX);
            assert!(b.next_tracks(u32::MAX, &mut tracks));
            assert_eq!(
                [l, r],
                [tracks[0][0] + tracks[1][0], tracks[0][1] + tracks[1][1]]
            );
            // 左へ寄せきったトラックは右に出ない
            assert_eq!(tracks[0][1], 0.0);
            let only_left = c.next(0b01);
            assert_eq!(only_left[1], 0.0);
            heard |= l != 0.0;
        }
        assert!(heard);
    }

    /// 曲の終わりの余韻は、鳴っている効果音の残り（上限 10 秒）。鳴っていなければ 0。
    #[test]
    fn tail_is_the_longest_remaining_sound() {
        let mut s = SfxSynth::<2>::new(22_050, 2);
        assert_eq!(s.tail_frames(), 0);
        s.set_tone(0, 2); // 爆発（長い）
        s.note_on(0, 60, 15);
        let n = s.tail_frames();
        assert!(n > 22_050 / 2 && n <= 22_050 * MAX_TAIL_SECS, "{n}");
        s.next(u32::MAX);
        assert_eq!(s.tail_frames(), n - 1);
        s.reset();
        assert_eq!(s.tail_frames(), 0);
    }
}
