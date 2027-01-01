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
//! - 録音ごとに、中身を 8 ビットの PCM か 4 ビットの ADPCM（IMA 方式。1 サンプル 4 ビットで、大きさは半分。
//!   16 ビットの精度で戻す）で持てる。ADPCM は鳴らしながら前から順に戻す（[`adpcm`]）。音程を上げて
//!   飛ばしたサンプルも順に戻すので、どの高さでも同じ録音の値になる。ループで始まりへ戻るときは、表に
//!   書いたループの始まりの状態から戻し直す。
//! - `next` で確保しない。音程の計算（鳴らし始め・音程を変えたとき）だけ浮動小数点を使い、鳴らす間は整数。
//!
//! 録音の表のバイト列（すべて little-endian）：
//!
//! ```text
//! 速さ（u16、Hz）
//! 録音の数（u8、0〜8）
//! 録音ごとに：スロット（u8、0〜7。128 を足すと ADPCM） 元の高さ（u8、MIDI ノート番号）
//!   長さ（u16、サンプル数） ループの始まり（u16） ループの長さ（u16、0 はループなし。始まり + 長さ ≦ 長さ）
//!   ADPCM なら：始まりの予測値（i16） 始まりの段（u8、0〜88）
//!     ループの始まりの予測値（i16） ループの始まりの段（u8、0〜88）
//!   中身（PCM は i8 × 長さ。ADPCM は 4 ビット × 長さ、1 バイトに下の 4 ビットから 2 つ）
//! ```
//!
//! ADPCM の録音を持たない表は、ADPCM を足す前と同じ形（同じバイト列）。

#![forbid(unsafe_code)]

use super::common::{mix, spread, PAN_CENTER, PAN_MAX};
use crate::pitch::{ratio_q32, Q8};
use crate::Synth;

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

pub mod adpcm;

/// 録音の表の 1 つの録音の場所。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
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
    /// 中身が 4 ビットの ADPCM か（`false` は 8 ビットの PCM）。
    pub adpcm: bool,
    /// ADPCM の始まりの復号の状態（最初のサンプルを戻す前）。録音の頭の音の立ち上がりを刻みが追えるよう、
    /// 符号化の側が選んで書く。
    pub start_state: adpcm::State,
    /// ADPCM のループの始まりの復号の状態（ループの始まりのサンプルを戻す前）。
    pub loop_state: adpcm::State,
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
            let head = *bytes.get(i)?;
            let adpcm = head & 0x80 != 0;
            let slot = usize::from(head & 0x7f);
            let root = *bytes.get(i + 1)?;
            let len = u16::from_le_bytes([*bytes.get(i + 2)?, *bytes.get(i + 3)?]);
            let loop_start = u16::from_le_bytes([*bytes.get(i + 4)?, *bytes.get(i + 5)?]);
            let loop_len = u16::from_le_bytes([*bytes.get(i + 6)?, *bytes.get(i + 7)?]);
            i += 8;
            let mut start_state = adpcm::State::default();
            let mut loop_state = adpcm::State::default();
            if adpcm {
                for st in [&mut start_state, &mut loop_state] {
                    st.pred = i16::from_le_bytes([*bytes.get(i)?, *bytes.get(i + 1)?]);
                    st.index = *bytes.get(i + 2)?;
                    if st.index > adpcm::MAX_INDEX {
                        return None;
                    }
                    i += 3;
                }
            }
            if slot >= SLOTS
                || slots[slot].is_some()
                || len == 0
                || root > 127
                || u32::from(loop_start) + u32::from(loop_len) > u32::from(len)
            {
                return None;
            }
            let size = if adpcm {
                usize::from(len).div_ceil(2)
            } else {
                usize::from(len)
            };
            let end = i.checked_add(size)?;
            if end > bytes.len() {
                return None;
            }
            slots[slot] = Some(SampleInfo {
                offset: u32::try_from(i).ok()?,
                len,
                root,
                loop_start,
                loop_len,
                adpcm,
                start_state,
                loop_state,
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
    /// ADPCM の復号の状態（PCM の録音では使わない）。
    dec: Decoder,
}

/// ADPCM を前から順に戻す途中の状態。直前に戻した 2 つの値を覚え、同じ位置・1 つ前の位置はすぐ返す。
#[derive(Debug, Clone, Copy)]
struct Decoder {
    state: adpcm::State,
    /// 次に戻すサンプルの位置。
    next: u32,
    /// `next − 1` と `next − 2` の位置の値。
    last: i16,
    prev: i16,
}

impl Decoder {
    const START: Self = Self {
        state: adpcm::State { pred: 0, index: 0 },
        next: 0,
        last: 0,
        prev: 0,
    };

    /// `k` 番目のサンプルの値。`k` まで前から戻す。前へ戻る（ループで始まりへ戻った）ときは、
    /// ループの始まりの状態（`k` がループの中なら）か録音の頭から戻し直す。
    fn at(&mut self, info: &SampleInfo, body: &[u8], k: u32) -> i16 {
        if k + 1 == self.next {
            return self.last;
        }
        if k + 2 == self.next {
            return self.prev;
        }
        if k + 1 < self.next {
            *self = if info.loops() && k >= u32::from(info.loop_start) {
                Self {
                    state: info.loop_state,
                    next: u32::from(info.loop_start),
                    ..Self::START
                }
            } else {
                Self {
                    state: info.start_state,
                    ..Self::START
                }
            };
        }
        while self.next <= k {
            self.prev = self.last;
            self.last = adpcm::decode(&mut self.state, adpcm::nibble(body, self.next as usize));
            self.next += 1;
        }
        self.last
    }
}

impl Voice {
    /// 鳴らし始める録音。
    fn new(info: SampleInfo, step: u32) -> Self {
        Self {
            info,
            pos: 0,
            step,
            fade: 0,
            fade_total: 1,
            dec: Decoder {
                state: info.start_state,
                ..Decoder::START
            },
        }
    }

    /// `k` 番目のサンプルの値（16 ビットの範囲。8 ビットの PCM は 256 倍）。
    fn value(&mut self, data: &[u8], k: usize) -> i32 {
        let off = self.info.offset as usize;
        if self.info.adpcm {
            let body = data.get(off..).unwrap_or(&[]);
            i32::from(self.dec.at(&self.info, body, k as u32))
        } else {
            data.get(off + k).map_or(0, |&b| i32::from(b as i8)) << 8
        }
    }

    /// ループの始まりの値（補うとき、ループの終わりの次に使う）。ADPCM はループの始まりの状態から 1 つ戻す
    /// （順に戻している途中の状態は変えない）。
    fn loop_start_value(&mut self, data: &[u8]) -> i32 {
        let k = usize::from(self.info.loop_start);
        if self.info.adpcm {
            let body = data.get(self.info.offset as usize..).unwrap_or(&[]);
            let mut st = self.info.loop_state;
            i32::from(adpcm::decode(&mut st, adpcm::nibble(body, k)))
        } else {
            self.value(data, k)
        }
    }

    /// 今の位置の値（16 ビットの範囲）。`interp` なら次のサンプルとの間を直線で補う。
    fn sample(&mut self, data: &[u8], interp: bool) -> i32 {
        let idx = (self.pos >> 16) as usize;
        let a = self.value(data, idx);
        if !interp {
            return a;
        }
        let b = if self.info.loops()
            && idx + 1 == usize::from(self.info.loop_start) + usize::from(self.info.loop_len)
        {
            // ループの終わりの次はループの始まり
            self.loop_start_value(data)
        } else if idx + 1 < usize::from(self.info.len) {
            self.value(data, idx + 1)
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
        // 最後のサンプルの途中にいても、そのサンプルはまだ鳴る（切り上げ）
        let left = (u32::from(self.info.len) << 16).saturating_sub(self.pos);
        if self.step == 0 {
            0
        } else {
            left.div_ceil(self.step)
        }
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

/// The `pcm` synth: plays 8-bit PCM or 4-bit ADPCM recordings on four channels, borrowing the recording table.
///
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
        // 比 = 2^((key − 元の高さ) / 12 + ずれ)。Q32.32 の比 × 録音のレート ÷ 出力のレート を Q16.16 にする。
        // 整数だけで計算する（ビブラートで毎フレーム呼ばれるため）
        let semis = i32::from(key) - i32::from(info.root);
        let ratio = ratio_q32((semis * 100 * Q8).saturating_add(pitch_q8));
        let den = u64::from(self.sr) << 16;
        let step = (ratio
            .saturating_mul(u64::from(self.bank.rate))
            .saturating_add(den / 2))
            / den;
        step.min(u64::from(u32::MAX)) as u32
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
                // acc は 16 ビットの範囲（8 ビットの PCM は 256 倍）。`v15` の 127 × 256 がほぼ 1 になる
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
            c.voice = Some(Voice::new(info, step));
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
mod tests;
