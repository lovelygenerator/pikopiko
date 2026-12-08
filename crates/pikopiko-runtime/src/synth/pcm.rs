//! 録音を鳴らす 8 ビットの PCM 音源 `pcm`。`#![no_std]` で、ヒープを使わない。[`crate::Synth`] を実装する。
//!
//! 何のためにあるか：16 ビット機の BGM のドラム（ハイハット・音程の下がるキック・スネア）を、録音で
//! 鳴らすため。FM（`fm4`）や PSG では作りにくい音を、1 曲の中で音源を組み合わせて（`#synth fm4 A-F` と
//! `#synth pcm G-J`）足す。マイコン・Web・Android のどこでも同じ音で鳴る。
//!
//! なぜこの形か：
//! - 録音は 8 ビットの符号つき PCM（モノラル）を 1 つの速さ（[`Bank::rate`]、既定 16000Hz）でまとめた
//!   「録音の表」（[`Bank`]）で持つ。表のバイト列は、イベント列バイナリの録音の表のブロックと同じ形で、
//!   音源はバイト列をコピーせずに借りて鳴らす（[`PcmSynth`] はバイト列の持ち方 `B` を選べる。マイコンでは
//!   バイナリの中身 `&[u8]`、PC では `Vec<u8>`）。フラッシュに置いたバイナリなら RAM を使わない。
//! - 鍵盤の高さで再生の速さを変える（元の高さで元の速さ。サンプラーと同じ）。位置は 16 ビットの小数を持つ
//!   固定小数点で進め、既定は間を補わない（8 ビットらしい粗さ）。[`param::INTERP`] で直線で補う。
//! - 既定は最後まで鳴らす（ワンショット。ドラム向け）。[`param::ONESHOT`] を 0 にすると、離したら止める。
//!   止めるとき・同じチャンネルで弾き直したときは、前の音を約 1ms で下げてから切り替える（プチノイズを防ぐ）。
//! - ループ点を持つ録音は、ループの終わりまで来たらループの始まりへ戻り、押している間鳴り続ける
//!   （一般的なサンプラーと同じ）。離すと、ループしたまま [`param::RELEASE`] の長さで下げて止める
//!   （ループする録音は終わらないので、`%oneshot` によらず離したら止める）。
//!
//! 約束：
//! - チャンネルは 4 つ（トラック A〜D）。1 チャンネルは同時に 1 つの録音（と、下げている途中の前の音）。
//! - 音色 `@0`〜`@7` が録音の表のスロット 0〜7 を選ぶ。空のスロットは鳴らない。
//! - 音量 `v`（0〜15）は 1 段 2dB、`v0` は無音。
//! - 録音の長さは 1 つ 65535 サンプルまで（表の形の上限）。
//! - `next` で確保しない。音程の計算（鳴らし始め・音程を変えたとき）だけ浮動小数点を使い、鳴らす間は整数。
//!
//! 録音の表のバイト列（すべて little-endian）：
//!
//! ```text
//! 速さ（u16、Hz）
//! 録音の数（u8、0〜8）
//! 録音ごとに：スロット（u8、0〜7） 元の高さ（u8、MIDI ノート番号） 長さ（u16、サンプル数）
//!   ループの始まり（u16） ループの長さ（u16、0 はループなし。始まり + 長さ ≦ 長さ） 中身（i8 × 長さ）
//! ```

#![forbid(unsafe_code)]

use super::common::{mix, spread, PAN_CENTER, PAN_MAX};
use crate::pitch::pitch_ratio;
use crate::{key_to_hz, round_u32, Synth};

/// チャンネルの数。
pub const CHANNELS: usize = 4;

/// 録音のスロットの数（`@0`〜`@7`）。
pub const SLOTS: usize = 8;

/// 録音の速さの既定（Hz）。
pub const DEFAULT_RATE: u32 = 16_000;

/// 録音の速さの範囲（Hz）。
pub const MIN_RATE: u32 = 8_000;
/// 録音の速さの範囲（Hz）。
pub const MAX_RATE: u32 = 32_000;

/// 1 つの録音の長さの上限（サンプル）。
pub const MAX_LEN: usize = u16::MAX as usize;

/// 元の高さの既定（`o4 c`）。
pub const DEFAULT_ROOT: u8 = 60;

/// パラメータ番号（`%名前=値` の添字）。pikopiko の `pcm` 音源の説明と同じ順。
pub mod param {
    /// トラックのパン（0 = 左、8 = 中央、16 = 右）。
    pub const PAN: u8 = 0;
    /// 1 = 最後まで鳴らす（既定）、0 = 離したら止める。
    pub const ONESHOT: u8 = 1;
    /// 0 = 間を補わない（既定）、1 = 直線で補う。
    pub const INTERP: u8 = 2;
    /// 離したときに下げる長さ（ミリ秒、0〜2000。0 は約 1ms）。ループする録音と `%oneshot=0` に効く。
    pub const RELEASE: u8 = 3;
}

/// [`param::RELEASE`] の上限（ミリ秒）。
pub const MAX_RELEASE_MS: u32 = 2000;

/// 各チャンネルの出力に掛ける倍率（4 チャンネルを足しても大きくなりすぎないように）。
const CHANNEL_GAIN: f32 = 0.5;

/// 前の音を下げる長さ（秒の逆数。1ms）。
const FADE_PER_SEC: u32 = 1000;

/// 音量 `v`（0〜15）の倍率（1/256 単位、1 段 2dB。`v0` は無音）。
const VOL: [u16; 16] = [
    0, 26, 32, 41, 51, 65, 81, 102, 128, 162, 204, 256, 323, 406, 512, 645,
];
/// [`VOL`] の `v15` を 1 にする割り算（`645 × 128` で 8 ビットの最大を 1 にする）。
const VOL_FULL: f32 = 645.0 * 128.0;

/// 録音の表の 1 つの録音の場所。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleInfo {
    /// 表のバイト列の中で、中身が始まる位置。
    pub offset: u32,
    /// 長さ（サンプル数、1 以上）。
    pub len: u16,
    /// 元の高さ（MIDI ノート番号）。
    pub root: u8,
    /// ループの始まり（サンプル）。
    pub loop_start: u16,
    /// ループの長さ（サンプル。0 はループなし）。
    pub loop_len: u16,
}

impl SampleInfo {
    /// ループするか。
    pub fn loops(&self) -> bool {
        self.loop_len > 0
    }
}

/// 録音の表（バイト列を読んだ目次）。中身は持たず、バイト列の位置だけを覚える。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bank {
    /// 録音の速さ（Hz）。
    pub rate: u32,
    /// スロットごとの録音（空なら `None`）。
    pub slots: [Option<SampleInfo>; SLOTS],
}

impl Bank {
    /// 録音のない表（速さは既定）。
    pub const EMPTY: Self = Self {
        rate: DEFAULT_RATE,
        slots: [None; SLOTS],
    };

    /// 録音の表のバイト列（モジュールの説明の形）を読む。形が違う・長さが合わない・速さが範囲の外・
    /// スロットが範囲の外・同じスロットが 2 回・長さが 0 なら `None`。
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let rate = u32::from(u16::from_le_bytes([*bytes.first()?, *bytes.get(1)?]));
        if !(MIN_RATE..=MAX_RATE).contains(&rate) {
            return None;
        }
        let count = usize::from(*bytes.get(2)?);
        if count > SLOTS {
            return None;
        }
        let mut slots = [None; SLOTS];
        let mut i = 3usize;
        for _ in 0..count {
            let slot = usize::from(*bytes.get(i)?);
            let root = *bytes.get(i + 1)?;
            let len = u16::from_le_bytes([*bytes.get(i + 2)?, *bytes.get(i + 3)?]);
            let loop_start = u16::from_le_bytes([*bytes.get(i + 4)?, *bytes.get(i + 5)?]);
            let loop_len = u16::from_le_bytes([*bytes.get(i + 6)?, *bytes.get(i + 7)?]);
            i += 8;
            if slot >= SLOTS
                || slots[slot].is_some()
                || len == 0
                || root > 127
                || u32::from(loop_start) + u32::from(loop_len) > u32::from(len)
            {
                return None;
            }
            let end = i.checked_add(usize::from(len))?;
            if end > bytes.len() {
                return None;
            }
            slots[slot] = Some(SampleInfo {
                offset: u32::try_from(i).ok()?,
                len,
                root,
                loop_start,
                loop_len,
            });
            i = end;
        }
        (i == bytes.len()).then_some(Self { rate, slots })
    }
}

/// 鳴っている 1 つの録音。
#[derive(Debug, Clone, Copy)]
struct Voice {
    info: SampleInfo,
    /// 位置（16 ビットの小数を持つ固定小数点のサンプル）。
    pos: u32,
    /// 1 出力サンプルあたりの位置の増分（同じ固定小数点）。
    step: u32,
    /// 下げている途中なら、残りの出力サンプル数（0 なら下げていない）。
    fade: u32,
    /// 下げ始めたときの長さ（[`Self::fade`] の分母）。
    fade_total: u32,
}

impl Voice {
    /// 今の位置の値（-128〜127 を 256 倍した範囲）。`interp` なら次のサンプルとの間を直線で補う。
    fn sample(&self, data: &[u8], interp: bool) -> i32 {
        let idx = (self.pos >> 16) as usize;
        let at = |k: usize| -> i32 {
            data.get(self.info.offset as usize + k)
                .map_or(0, |&b| i32::from(b as i8))
        };
        let a = at(idx) << 8;
        if !interp {
            return a;
        }
        let next = if self.info.loops()
            && idx + 1 == usize::from(self.info.loop_start) + usize::from(self.info.loop_len)
        {
            // ループの終わりの次はループの始まり
            usize::from(self.info.loop_start)
        } else {
            idx + 1
        };
        let b = if next < usize::from(self.info.len) {
            at(next) << 8
        } else {
            0
        };
        let frac = (self.pos & 0xffff) as i32;
        a + (((b - a) * frac) >> 16)
    }

    /// 1 出力サンプル進める。ループする録音はループの終わりで始まりへ戻る。最後まで進んだら `false`。
    fn advance(&mut self) -> bool {
        self.pos = self.pos.saturating_add(self.step);
        if self.info.loops() {
            let end = (u32::from(self.info.loop_start) + u32::from(self.info.loop_len)) << 16;
            let span = u32::from(self.info.loop_len) << 16;
            while self.pos >= end {
                self.pos -= span;
            }
        }
        (self.pos >> 16) < u32::from(self.info.len)
    }

    /// 残りの出力サンプル数（目安。ループする録音は、下げ始めるまで終わらない）。
    fn remaining(&self) -> u32 {
        if self.info.loops() {
            return u32::MAX;
        }
        let left = (u32::from(self.info.len) << 16).saturating_sub(self.pos);
        left.checked_div(self.step).unwrap_or(0)
    }
}

/// 1 チャンネルの状態。
#[derive(Debug, Clone, Copy)]
struct Channel {
    /// 次に鳴らす録音のスロット（`@n`）。
    slot: u8,
    key: u8,
    pitch_q8: i32,
    vel: u8,
    pan: u8,
    oneshot: bool,
    interp: bool,
    /// 離したときに下げる長さ（ミリ秒）。
    release_ms: u16,
    /// 鳴っている録音。
    voice: Option<Voice>,
    /// 下げている途中の前の音。
    old: Option<Voice>,
}

impl Channel {
    const NEW: Self = Self {
        slot: 0,
        key: DEFAULT_ROOT,
        pitch_q8: 0,
        vel: 15,
        pan: PAN_CENTER,
        oneshot: true,
        interp: false,
        release_ms: 0,
        voice: None,
        old: None,
    };
}

/// `pcm` の本体。モジュールの説明を参照。`B` は録音の表のバイト列の持ち方（`&[u8]`・`Vec<u8>` など）。
pub struct PcmSynth<B> {
    data: B,
    bank: Bank,
    sr: u32,
    used: usize,
    /// 前の音を下げる長さ（出力サンプル）。
    fade_len: u32,
    ch: [Channel; CHANNELS],
}

impl<B: AsRef<[u8]> + Send> PcmSynth<B> {
    /// 録音の表 `data`（モジュールの説明の形）で作る。`channels` は使うチャンネルの数（4 まで）。
    /// 表が読めなければ `None`。
    pub fn new(data: B, sample_rate: u32, channels: usize) -> Option<Self> {
        let bank = Bank::parse(data.as_ref())?;
        let sr = sample_rate.max(1);
        Some(Self {
            data,
            bank,
            sr,
            used: channels.min(CHANNELS),
            fade_len: (sr / FADE_PER_SEC).max(1),
            ch: [Channel::NEW; CHANNELS],
        })
    }

    /// 録音の表の目次。
    pub fn bank(&self) -> &Bank {
        &self.bank
    }

    /// 鳴っている録音の位置の増分（音の高さ・`%`・音程のずれから）。
    fn step(&self, info: SampleInfo, key: u8, pitch_q8: i32) -> u32 {
        let ratio = key_to_hz(key) / key_to_hz(info.root) * pitch_ratio(pitch_q8);
        round_u32(ratio * f64::from(self.bank.rate) / f64::from(self.sr) * 65536.0)
    }

    /// 鳴っている音を下げ始める（前の音として残す）。
    fn start_fade(c: &mut Channel, fade_len: u32) {
        if let Some(mut v) = c.voice.take() {
            v.fade = fade_len.max(1);
            v.fade_total = v.fade;
            c.old = Some(v);
        }
    }

    /// 離したときに下げる長さ（出力サンプル。`%release` が 0 なら約 1ms）。
    fn release_len(&self, c: &Channel) -> u32 {
        if c.release_ms == 0 {
            self.fade_len
        } else {
            (u64::from(c.release_ms) * u64::from(self.sr) / 1000).max(1) as u32
        }
    }

    /// 1 サンプル進め、チャンネルごとの音（パンと倍率の前）を返す。
    fn channel_out(&mut self, audible: u32) -> [f32; CHANNELS] {
        let data = self.data.as_ref();
        let mut out = [0.0f32; CHANNELS];
        for (i, (c, o)) in self.ch.iter_mut().zip(out.iter_mut()).enumerate() {
            if i >= self.used {
                break;
            }
            let mut acc: i32 = 0;
            if let Some(v) = &mut c.voice {
                acc += v.sample(data, c.interp);
                if !v.advance() {
                    c.voice = None;
                }
            }
            if let Some(v) = &mut c.old {
                let s = v.sample(data, c.interp);
                // 残りの長さに比例して下げる
                acc += (i64::from(s) * i64::from(v.fade) / i64::from(v.fade_total)) as i32;
                v.fade -= 1;
                if v.fade == 0 || !v.advance() {
                    c.old = None;
                }
            }
            if audible & (1 << i) != 0 {
                let g = i32::from(VOL[usize::from(c.vel.min(15))]);
                // acc は 8 ビットの値の 256 倍。`v15` の 127 がほぼ 1 になる
                *o = acc as f32 * g as f32 / (VOL_FULL * 256.0);
            }
        }
        out
    }
}

impl<B: AsRef<[u8]> + Send> Synth for PcmSynth<B> {
    fn channels(&self) -> usize {
        self.used
    }

    fn reset(&mut self) {
        self.ch = [Channel::NEW; CHANNELS];
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        if let Some(c) = self.ch.get_mut(ch) {
            c.slot = tone;
        }
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        let Some(c) = self.ch.get_mut(ch) else {
            return;
        };
        match param {
            param::PAN => c.pan = value.min(u32::from(PAN_MAX)) as u8,
            param::ONESHOT => c.oneshot = value != 0,
            param::INTERP => c.interp = value != 0,
            param::RELEASE => c.release_ms = value.min(MAX_RELEASE_MS) as u16,
            _ => {}
        }
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        let c = self.ch.get(ch)?;
        match param {
            param::PAN => Some(u32::from(c.pan)),
            param::ONESHOT => Some(u32::from(c.oneshot)),
            param::INTERP => Some(u32::from(c.interp)),
            param::RELEASE => Some(u32::from(c.release_ms)),
            _ => None,
        }
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        if ch >= self.used {
            return;
        }
        let fade_len = self.fade_len;
        let info = self
            .bank
            .slots
            .get(usize::from(self.ch[ch].slot))
            .copied()
            .flatten();
        let pitch_q8 = self.ch[ch].pitch_q8;
        let step = info.map(|i| self.step(i, key, pitch_q8));
        let c = &mut self.ch[ch];
        Self::start_fade(c, fade_len);
        c.key = key;
        c.vel = vel.min(15);
        if let (Some(info), Some(step)) = (info, step) {
            c.voice = Some(Voice {
                info,
                pos: 0,
                step,
                fade: 0,
                fade_total: 1,
            });
        }
    }

    fn note_off(&mut self, ch: usize) {
        let Some(c) = self.ch.get(ch) else {
            return;
        };
        // ループする録音は終わらないので、`%oneshot` によらず離したら下げて止める
        let loops = c.voice.is_some_and(|v| v.info.loops());
        if !c.oneshot || loops {
            let len = self.release_len(c);
            Self::start_fade(&mut self.ch[ch], len);
        }
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if let Some(c) = self.ch.get_mut(ch) {
            c.vel = vel.min(15);
        }
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        if ch >= self.used {
            return;
        }
        self.ch[ch].pitch_q8 = cents_q8;
        let key = self.ch[ch].key;
        if let Some(info) = self.ch[ch].voice.map(|v| v.info) {
            let step = self.step(info, key, cents_q8);
            if let Some(v) = &mut self.ch[ch].voice {
                v.step = step;
            }
        }
    }

    fn key_range(&self, _ch: usize) -> (u8, u8) {
        (0, 127)
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        let out = self.channel_out(audible);
        mix(&out, self.ch.iter().map(|c| c.pan), CHANNEL_GAIN)
    }

    fn next_tracks(&mut self, audible: u32, dst: &mut [[f32; 2]]) -> bool {
        // `next` と同じ音を、パンを掛けたまま混ぜずにチャンネルごとに出す
        let out = self.channel_out(audible);
        spread(&out, self.ch.iter().map(|c| c.pan), CHANNEL_GAIN, dst);
        true
    }

    /// 曲の終わりの余韻：鳴っている録音の残り（ワンショットは最後まで鳴るので、その長さ）。
    fn tail_frames(&self) -> u32 {
        self.ch
            .iter()
            .take(self.used)
            .flat_map(|c| [c.voice, c.old])
            .flatten()
            .map(|v| if v.fade > 0 { v.fade } else { v.remaining() })
            .max()
            // 離していないループは終わらないので、曲の終わりの余韻は 0.5 秒で切る
            .map_or(0, |n| n.min(self.sr / 2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;
    use std::vec::Vec;

    /// スロット 0 に `data` を入れた表（速さ `rate`、元の高さ 60）。
    fn bank(rate: u16, data: &[i8]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&rate.to_le_bytes());
        b.push(1);
        b.push(0);
        b.push(60);
        b.extend_from_slice(&(data.len() as u16).to_le_bytes());
        b.extend_from_slice(&[0, 0, 0, 0]);
        b.extend(data.iter().map(|&v| v as u8));
        b
    }

    /// [`bank`] にループ（始まり `start`、長さ `len`）を付けたもの。
    fn looped(rate: u16, data: &[i8], start: u16, len: u16) -> Vec<u8> {
        let mut b = bank(rate, data);
        b[7..9].copy_from_slice(&start.to_le_bytes());
        b[9..11].copy_from_slice(&len.to_le_bytes());
        b
    }

    #[test]
    fn parse_checks_the_shape() {
        let b = bank(16_000, &[1, 2, 3]);
        let p = Bank::parse(&b).unwrap();
        assert_eq!(p.rate, 16_000);
        assert_eq!(
            p.slots[0],
            Some(SampleInfo {
                offset: 11,
                len: 3,
                root: 60,
                loop_start: 0,
                loop_len: 0,
            })
        );
        assert!(Bank::parse(&b[..b.len() - 1]).is_none());
        assert!(Bank::parse(&bank(7_999, &[1])).is_none());
        assert!(Bank::parse(&bank(16_000, &[])).is_none());
        // 録音がない表
        assert_eq!(Bank::parse(&[0x80, 0x3e, 0]), Some(Bank::EMPTY));
        // ループが録音をはみ出す表は読まない
        assert!(Bank::parse(&looped(16_000, &[1, 2, 3], 2, 2)).is_none());
        assert!(Bank::parse(&looped(16_000, &[1, 2, 3], 1, 2)).is_some());
    }

    #[test]
    fn loop_repeats_while_held_and_releases() {
        // 0〜3 を鳴らした後、2〜3 を繰り返す
        let data = [10i8, 20, 30, 40];
        let mut s = PcmSynth::new(looped(16_000, &data, 2, 2), 16_000, 1).unwrap();
        s.note_on(0, 60, 15);
        let got: Vec<i32> = (0..10)
            .map(|_| (s.next(1)[0] / CHANNEL_GAIN * 128.0).round() as i32)
            .collect();
        assert_eq!(got, [10, 20, 30, 40, 30, 40, 30, 40, 30, 40]);
        assert!(s.tail_frames() > 0);
        // 離すと、ループしたまま %release（10ms = 160 サンプル）で下げて止まる
        s.set_param(0, param::RELEASE, 10);
        s.note_off(0);
        let rel: Vec<f32> = (0..170).map(|_| s.next(1)[0].abs()).collect();
        assert!(rel[0] > 0.0 && rel[80] > 0.0 && rel[80] < rel[0]);
        assert_eq!(rel[165], 0.0);
        assert_eq!(s.tail_frames(), 0);
    }

    #[test]
    fn plays_at_the_root_key_sample_for_sample() {
        // 出力と同じ速さ・元の高さなら、録音の値がそのまま並ぶ
        let data: Vec<i8> = (0..100).map(|i| (i as i8).wrapping_mul(3)).collect();
        let mut s = PcmSynth::new(bank(16_000, &data), 16_000, 1).unwrap();
        s.note_on(0, 60, 15);
        for &d in &data {
            let x = s.next(1)[0];
            let want = f32::from(d) / 128.0 * CHANNEL_GAIN;
            assert!((x - want).abs() < 1e-6, "{x} {want}");
        }
        // 最後まで鳴ったら止まる（ワンショットは離さなくても止まる）
        assert_eq!(s.next(1), [0.0, 0.0]);
        assert_eq!(s.tail_frames(), 0);
    }

    #[test]
    fn octave_up_plays_twice_as_fast() {
        let data = [100i8; 1000];
        let mut s = PcmSynth::new(bank(16_000, &data), 16_000, 1).unwrap();
        s.note_on(0, 72, 15);
        let n = (0..2000).take_while(|_| s.next(1)[0] != 0.0).count();
        assert_eq!(n, 500);
    }

    #[test]
    fn oneshot_off_stops_with_a_short_fade() {
        let data = [100i8; 16_000];
        let mut s = PcmSynth::new(bank(16_000, &data), 48_000, 1).unwrap();
        s.set_param(0, param::ONESHOT, 0);
        s.note_on(0, 60, 15);
        for _ in 0..100 {
            s.next(1);
        }
        s.note_off(0);
        let tail: Vec<f32> = (0..60).map(|_| s.next(1)[0]).collect();
        // 1ms（48 サンプル）で 0 まで下がる。途中で飛ばない
        assert!(tail.windows(2).all(|w| w[1] <= w[0]));
        assert!(tail[0] > 0.0);
        assert_eq!(tail[48], 0.0);
        // ワンショットなら離しても鳴り続ける
        let mut s = PcmSynth::new(bank(16_000, &data), 48_000, 1).unwrap();
        s.note_on(0, 60, 15);
        s.note_off(0);
        for _ in 0..100 {
            assert!(s.next(1)[0] > 0.0);
        }
    }

    #[test]
    fn empty_slot_and_v0_are_silent() {
        let mut s = PcmSynth::new(bank(16_000, &[100; 100]), 16_000, 1).unwrap();
        s.set_tone(0, 3);
        s.note_on(0, 60, 15);
        assert_eq!(s.next(1), [0.0, 0.0]);
        s.set_tone(0, 0);
        s.note_on(0, 60, 0);
        for _ in 0..60 {
            assert_eq!(s.next(1), [0.0, 0.0]);
        }
    }

    #[test]
    fn interp_smooths_between_samples() {
        let data = [0i8, 100, 0, 100];
        let mut a = PcmSynth::new(bank(16_000, &data), 32_000, 1).unwrap();
        a.note_on(0, 60, 15);
        let raw: Vec<f32> = (0..4).map(|_| a.next(1)[0]).collect();
        let mut b = PcmSynth::new(bank(16_000, &data), 32_000, 1).unwrap();
        b.set_param(0, param::INTERP, 1);
        b.note_on(0, 60, 15);
        let smooth: Vec<f32> = (0..4).map(|_| b.next(1)[0]).collect();
        // 補わないと同じ値が 2 回ずつ、補うと間に中間の値
        assert_eq!(raw[0], raw[1]);
        assert!(smooth[1] > 0.0 && smooth[1] < smooth[2]);
    }
}
