//! 曲（[`Song`]）をイベント列バイナリに変換する。PC 側で使う。
//! 形式は 1 つだけ。時間は 4分音符 10080 tick で数え、各表（音量エンベロープ・ビブラート・
//! デチューン・アルペジオ）は使っていなくても件数 0 で書く。
//!
//! 変換したバイト列は、`no_std` のランタイム `pikopiko_runtime::binary::Sequencer` で鳴らせる。
//! 形式の詳細は `docs/binary-format.md`。
//!
//! 小さくするための工夫：
//! - トラックごとに独立した命令列にし、チャンネル番号を書かない
//! - 音程は直前の音からの差（-16〜+15）で1バイト、直前と同じ長さの音符は待ちも含めて1バイト
//! - 同じ並びの2回目以降は後方参照（REF）にする（入れ子は 4 段まで）
//! - 時間は全イベントの tick の最大公約数を単位にする

use pikopiko_runtime::binary::{
    ext, ext_byte, op, synth_id, EXT_BLOCK_DUTIES, EXT_BLOCK_FM_PATCHES, EXT_BLOCK_PCM_BANK,
    EXT_BLOCK_SYNTHS, EXT_BLOCK_WAVES, FLAG_EXTENSIONS, FLAG_FRAME_50, FLAG_LOOP, FLAG_MARKERS,
    INITIAL_KEY, MAX_ARPS, MAX_DETUNES, MAX_DUTIES, MAX_ENVELOPES, MAX_FM_PATCHES, MAX_MARKERS,
    MAX_PCM_BANK, MAX_REF_DEPTH, MAX_SYNTH_NAME, MAX_TRACKS, MAX_VIBRATOS, MAX_WAVES, VERSION,
};
use pikopiko_runtime::rack::NO_SYNTH;

use pikopiko_runtime::{PATCH_LEN, WAVE_LEN};

use crate::compiler::song::{EventKind, Meter, Song, DEFAULT_VOLUME};

/// 変換できなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EncodeError {
    /// トラックがない。
    NoTracks,
    /// トラックが多すぎる（26 本まで）。
    TooManyTracks(usize),
    /// 時間が 32 ビットの単位数に収まらない。
    TooLong,
    /// 音量エンベロープが多すぎる（255 個まで）。
    TooManyEnvelopes(usize),
    /// ビブラートが多すぎる（255 個まで）。
    TooManyVibratos(usize),
    /// デチューンが多すぎる（255 個まで）。
    TooManyDetunes(usize),
    /// アルペジオが多すぎる（255 個まで）。
    TooManyArps(usize),
    /// マーカーが多すぎる（255 個まで）。
    TooManyMarkers(usize),
    /// 波形（`@wave`）が多すぎる（255 個まで）。コンパイラも同じ上限で止めるので、MML から作った
    /// 曲では起きない。`Song` を直接組み立てたときに、壊れたバイナリを書かずに止めるため。
    TooManyWaves(usize),
    /// 和音がある（イベント列バイナリは和音の命令を持たない）。
    Chord,
    /// ショット（`!名前`）がある（ショットは PC の `Player` だけで鳴らす）。
    Shot,
    /// 音色エンベロープ（`@duty`）が多すぎる（255 個まで）。コンパイラも同じ上限で止めるので、MML から
    /// 作った曲では起きない。`Song` を直接組み立てたときに、壊れたバイナリを書かずに止めるため。
    TooManyDuties(usize),
    /// FM 音源の音色（`@fm`）が上限（[`MAX_FM_PATCHES`]）より多い。
    TooManyFmPatches(usize),
    /// 音源の名前がバイナリの音源の割り当て表に入らない（長さが 0 か、
    /// [`pikopiko_runtime::binary::MAX_SYNTH_NAME`] バイトを超える）。内蔵の音源の名前では起きない。
    SynthName(String),
    /// 録音を鳴らす音源 `pcm` の録音の表が大きすぎる（[`MAX_PCM_BANK`] バイトまで）。値は表のバイト数。
    PcmBankTooLarge(usize),
}

impl crate::text::Localized for EncodeError {
    fn text_key(&self) -> &'static str {
        match self {
            EncodeError::NoTracks => "err-encode-no-tracks",
            EncodeError::TooManyTracks(_) => "err-encode-too-many-tracks",
            EncodeError::TooLong => "err-encode-too-long",
            EncodeError::Chord => "err-encode-chord",
            EncodeError::Shot => "err-encode-shot",
            EncodeError::TooManyDuties(_) => "err-encode-too-many-duties",
            EncodeError::TooManyEnvelopes(_) => "err-encode-too-many-envelopes",
            EncodeError::TooManyVibratos(_) => "err-encode-too-many-vibratos",
            EncodeError::TooManyDetunes(_) => "err-encode-too-many-detunes",
            EncodeError::TooManyArps(_) => "err-encode-too-many-arps",
            EncodeError::TooManyMarkers(_) => "err-encode-too-many-markers",
            EncodeError::TooManyWaves(_) => "err-encode-too-many-waves",
            EncodeError::SynthName(_) => "err-encode-synth-name",
            EncodeError::TooManyFmPatches(_) => "err-encode-too-many-fm-patches",
            EncodeError::PcmBankTooLarge(_) => "err-encode-pcm-bank-too-large",
        }
    }

    fn text_args(&self, f: &mut dyn FnMut(&'static str, crate::text::TextArg<'_>)) {
        use crate::text::TextArg::Int;
        if let EncodeError::SynthName(name) = self {
            f("name", crate::text::TextArg::Str(name));
            return;
        }
        let (n, max) = match *self {
            EncodeError::TooManyTracks(n) => (n, MAX_TRACKS),
            EncodeError::TooManyEnvelopes(n) => (n, MAX_ENVELOPES),
            EncodeError::TooManyVibratos(n) => (n, MAX_VIBRATOS),
            EncodeError::TooManyDetunes(n) => (n, MAX_DETUNES),
            EncodeError::TooManyArps(n) => (n, MAX_ARPS),
            EncodeError::TooManyMarkers(n) => (n, MAX_MARKERS),
            EncodeError::TooManyWaves(n) => (n, MAX_WAVES),
            EncodeError::TooManyDuties(n) => (n, MAX_DUTIES),
            EncodeError::TooManyFmPatches(n) => (n, MAX_FM_PATCHES),
            EncodeError::PcmBankTooLarge(n) => (n, MAX_PCM_BANK),
            _ => return,
        };
        f("count", Int(n as i64));
        f("max", Int(max as i64));
    }

    fn catalogs(&self) -> &'static [crate::text::Catalog] {
        crate::text_table::CATALOGS
    }
}

impl std::fmt::Display for EncodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::text::write_localized(f, self, crate::text::DEFAULT_LANG)
    }
}

impl std::error::Error for EncodeError {}

/// 変換の結果の内訳。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EncodeStats {
    /// 全体のバイト数。
    pub total: usize,
    /// ヘッダー（トラックの長さとエンベロープ表を含む）のバイト数。
    pub header: usize,
    /// ヘッダーのうち、エンベロープ表のバイト数（件数の分を含む）。
    pub envelopes: usize,
    /// ヘッダーのうち、ビブラート・デチューン・アルペジオの表のバイト数（件数の分を含む）。
    pub effects: usize,
    /// トラックごとのバイト数。
    pub tracks: Vec<usize>,
    /// 後方参照を使う前のトラックごとのバイト数。
    pub uncompressed: Vec<usize>,
}

fn varint(out: &mut Vec<u8>, mut v: u32) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

fn varint_len(v: u32) -> usize {
    let mut t = Vec::new();
    varint(&mut t, v);
    t.len()
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// 命令に変換する前の中間表現。
#[derive(Debug, Clone, Copy, PartialEq)]
enum Abs {
    Note {
        key: u8,
        legato: bool,
    },
    Off,
    Wait(u32),
    Volume(u8),
    Tone(u8),
    Param(u16, u32),
    /// テンポ（1/1000 BPM）。
    Tempo(u32),
    Envelope(u8),
    Vibrato(Option<u8>),
    Detune(Option<u8>),
    Arp(Option<u8>),
    Wave(u8),
    FmPatch(u8),
    /// 音色エンベロープの選択（`None` は解除）。
    Duty(Option<u8>),
    Portamento {
        cents: i16,
        frames: u16,
    },
    Loop,
}

/// デコーダの状態（後方参照は、入るときの状態が同じ場所どうしでしか使えない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DecState {
    last_key: u8,
    last_wait: u32,
    vel: u8,
}

#[derive(Debug, Clone)]
struct Token {
    bytes: Vec<u8>,
    entry: DecState,
    /// ループ点（後方参照の対象にしない）。
    barrier: bool,
}

/// 曲の `pcm` の音源ごとの録音の表（音源の番号と表のバイト列。`#sample` の録音のない音源は入れない）。
/// 大きすぎれば [`EncodeError::PcmBankTooLarge`]。`Player` と同じ変換（`synth::pcm::bank_bytes`）で作るので、
/// 同じ音になる。音源の番号は `Song::synths` の順（音源の割り当て表の番号と同じ）。
fn pcm_banks(song: &Song) -> Result<Vec<(u8, Vec<u8>)>, EncodeError> {
    #[cfg(feature = "pcm")]
    {
        let mut out = Vec::new();
        for (i, cfg) in song.synths.iter().enumerate() {
            if cfg.name != crate::synth::pcm::PCM.name || cfg.samples.is_empty() {
                continue;
            }
            let bank = crate::synth::pcm::bank_bytes(&cfg.samples, crate::synth::pcm::rate(cfg));
            if bank.len() > MAX_PCM_BANK {
                return Err(EncodeError::PcmBankTooLarge(bank.len()));
            }
            out.push((i as u8, bank));
        }
        Ok(out)
    }
    #[cfg(not(feature = "pcm"))]
    {
        let _ = song;
        Ok(Vec::new())
    }
}

/// 曲をイベント列バイナリにする。
pub fn encode(song: &Song) -> Result<Vec<u8>, EncodeError> {
    encode_with_stats(song).map(|(b, _)| b)
}

/// 曲をイベント列バイナリにし、大きさの内訳も返す。
pub fn encode_with_stats(song: &Song) -> Result<(Vec<u8>, EncodeStats), EncodeError> {
    let n = song.tracks.len();
    if n == 0 {
        return Err(EncodeError::NoTracks);
    }
    // 範囲つきの `#synth` の曲（音源の組み合わせ）は、拡張ヘッダーに音源の割り当て表を置く
    let synth_table = song.has_synth_ranges();
    if synth_table {
        if let Some(c) = song
            .synths
            .iter()
            .find(|c| c.name.is_empty() || c.name.len() > MAX_SYNTH_NAME)
        {
            return Err(EncodeError::SynthName(c.name.clone()));
        }
    }
    if n > MAX_TRACKS {
        return Err(EncodeError::TooManyTracks(n));
    }
    if song.envelopes.len() > MAX_ENVELOPES {
        return Err(EncodeError::TooManyEnvelopes(song.envelopes.len()));
    }
    if song.vibratos.len() > MAX_VIBRATOS {
        return Err(EncodeError::TooManyVibratos(song.vibratos.len()));
    }
    if song.detunes.len() > MAX_DETUNES {
        return Err(EncodeError::TooManyDetunes(song.detunes.len()));
    }
    if song.arps.len() > MAX_ARPS {
        return Err(EncodeError::TooManyArps(song.arps.len()));
    }
    if song.markers.len() > MAX_MARKERS {
        return Err(EncodeError::TooManyMarkers(song.markers.len()));
    }
    if song.waves.len() > MAX_WAVES {
        return Err(EncodeError::TooManyWaves(song.waves.len()));
    }
    if song.duties.len() > MAX_DUTIES {
        return Err(EncodeError::TooManyDuties(song.duties.len()));
    }
    if song.fm_patches.len() > MAX_FM_PATCHES {
        return Err(EncodeError::TooManyFmPatches(song.fm_patches.len()));
    }
    // 録音を鳴らす音源 `pcm` の録音の表（`#sample` の録音のある `pcm` ごとに 1 つ）
    let pcm_banks = pcm_banks(song)?;
    // マーカーか 4/4 以外の拍子がある曲は、マーカーと拍子の表を書く（flags のビット 2）
    let has_markers = !song.markers.is_empty() || song.meter != Meter::default();
    // 時間の単位：すべての tick の最大公約数
    let mut unit = 0u64;
    for e in &song.events {
        unit = gcd(unit, e.tick);
    }
    unit = gcd(unit, song.length_ticks);
    if let Some(l) = song.loop_tick {
        unit = gcd(unit, l);
    }
    for m in &song.markers {
        unit = gcd(unit, m.tick);
    }
    let unit = unit.max(1);
    // 1 フレーム 1/50 秒の曲（`#frame 50`）は flags のビット 1 を立てる
    let frame_50 = song.frame_hz == 50;
    let header_unit = unit;
    let to_units = |t: u64| -> Result<u32, EncodeError> {
        u32::try_from(t / unit).map_err(|_| EncodeError::TooLong)
    };
    let length = to_units(song.length_ticks)?;
    let loop_at = song.loop_tick.map(to_units).transpose()?;

    let restore = song
        .loop_tick
        .map(|l| restore_block(song, l))
        .unwrap_or_default();

    let mut track_bytes = Vec::with_capacity(n);
    let mut uncompressed = Vec::with_capacity(n);
    for t in 0..n {
        let abs = track_ops(song, t as u8, unit, song.loop_tick)?;
        let tokens = tokenize(&abs, if t == 0 { &restore } else { &[] });
        uncompressed.push(tokens.iter().map(|t| t.bytes.len()).sum());
        track_bytes.push(compress(&tokens));
    }

    let mut out = Vec::new();
    let mut flags = if loop_at.is_some() { FLAG_LOOP } else { 0 };
    if frame_50 {
        flags |= FLAG_FRAME_50;
    }
    if has_markers {
        flags |= FLAG_MARKERS;
    }
    // 波形（`@wave`）・音色エンベロープ（`@duty`）を使う曲と、音源を組み合わせた曲は、拡張ヘッダーに表を置く
    let blocks = usize::from(!song.waves.is_empty())
        + usize::from(!song.duties.is_empty())
        + usize::from(synth_table)
        + usize::from(!song.fm_patches.is_empty())
        + pcm_banks.len();
    if blocks > 0 {
        flags |= FLAG_EXTENSIONS;
    }
    out.push((VERSION << 4) | flags);
    out.push(match song.primary_synth().name.as_str() {
        "basic" => synth_id::BASIC,
        "ay-3-8912" => synth_id::AY_3_8912,
        "ym2149" => synth_id::YM2149,
        _ => synth_id::OTHER,
    });
    out.push(n as u8);
    varint(
        &mut out,
        u32::try_from(header_unit).map_err(|_| EncodeError::TooLong)?,
    );
    varint(&mut out, length);
    if let Some(l) = loop_at {
        varint(&mut out, l);
    }
    if has_markers {
        out.push(song.meter.num);
        out.push(song.meter.den);
        varint(&mut out, song.markers.len() as u32);
        for m in &song.markers {
            varint(&mut out, to_units(m.tick)?);
        }
    }
    // 表はいつも全部書く（使っていなければ件数 0）
    let env_start = out.len();
    varint(&mut out, song.envelopes.len() as u32);
    for e in &song.envelopes {
        varint(&mut out, e.steps.len() as u32);
        varint(&mut out, e.loop_at.map_or(0, |l| l as u32 + 1));
        varint(&mut out, e.release_at.map_or(0, |r| r as u32 + 1));
        out.extend_from_slice(&e.steps);
    }
    let envelopes = out.len() - env_start;
    let fx_start = out.len();
    varint(&mut out, song.vibratos.len() as u32);
    for v in &song.vibratos {
        out.extend_from_slice(&[v.delay, v.speed, v.depth]);
    }
    write_steps_table(&mut out, &song.detunes);
    // アルペジオ表はデチューン表と同じ形（段はセント = 半音 × 100）
    write_steps_table(&mut out, &song.arps);
    if blocks > 0 {
        // 拡張ヘッダー：ブロックの数、続いてブロック（番号、長さ、中身）。波形表（`EXT_BLOCK_WAVES`）、
        // 音色エンベロープ表（`EXT_BLOCK_DUTIES`）、音源の割り当て表（`EXT_BLOCK_SYNTHS`）の順
        varint(&mut out, blocks as u32);
        if !song.waves.is_empty() {
            let mut block = Vec::with_capacity(1 + song.waves.len() * WAVE_LEN);
            varint(&mut block, song.waves.len() as u32);
            for w in &song.waves {
                block.extend(w.iter().map(|&v| v as u8));
            }
            out.push(EXT_BLOCK_WAVES);
            varint(&mut out, block.len() as u32);
            out.extend_from_slice(&block);
        }
        if !song.duties.is_empty() {
            // 音量エンベロープ表と同じ形の件
            let mut block = Vec::new();
            varint(&mut block, song.duties.len() as u32);
            for e in &song.duties {
                varint(&mut block, e.steps.len() as u32);
                varint(&mut block, e.loop_at.map_or(0, |l| l as u32 + 1));
                varint(&mut block, e.release_at.map_or(0, |r| r as u32 + 1));
                block.extend_from_slice(&e.steps);
            }
            out.push(EXT_BLOCK_DUTIES);
            varint(&mut out, block.len() as u32);
            out.extend_from_slice(&block);
        }
        if synth_table {
            // 音源の数、音源ごとの名前、トラックごとの音源の番号（どの音源にも属さなければ NO_SYNTH）
            let mut block = Vec::new();
            varint(&mut block, song.synths.len() as u32);
            for c in &song.synths {
                varint(&mut block, c.name.len() as u32);
                block.extend_from_slice(c.name.as_bytes());
            }
            for t in 0..n {
                block.push(song.synth_index(t).map_or(NO_SYNTH, |i| i as u8));
            }
            out.push(EXT_BLOCK_SYNTHS);
            varint(&mut out, block.len() as u32);
            out.extend_from_slice(&block);
        }
        if !song.fm_patches.is_empty() {
            // FM 音色表：音色の数、音色ごとの PATCH_LEN バイト
            let mut block = Vec::with_capacity(1 + song.fm_patches.len() * PATCH_LEN);
            varint(&mut block, song.fm_patches.len() as u32);
            for p in &song.fm_patches {
                block.extend_from_slice(p);
            }
            out.push(EXT_BLOCK_FM_PATCHES);
            varint(&mut out, block.len() as u32);
            out.extend_from_slice(&block);
        }
        for (synth, bank) in &pcm_banks {
            // 録音の表：音源の番号と、`synth::pcm` の録音の表のバイト列
            out.push(EXT_BLOCK_PCM_BANK);
            varint(&mut out, bank.len() as u32 + 1);
            out.push(*synth);
            out.extend_from_slice(bank);
        }
    }
    let effects = out.len() - fx_start;
    let mut header = out.len();
    for b in &track_bytes {
        let before = out.len();
        varint(&mut out, b.len() as u32);
        header += out.len() - before;
        out.extend_from_slice(b);
    }
    let stats = EncodeStats {
        total: out.len(),
        header,
        envelopes,
        effects,
        tracks: track_bytes.iter().map(|b| b.len()).collect(),
        uncompressed,
    };
    Ok((out, stats))
}

/// デチューン表（アルペジオ表も同じ形）を書く。
fn write_steps_table(out: &mut Vec<u8>, table: &[crate::compiler::song::DetuneEnvelope]) {
    varint(out, table.len() as u32);
    for d in table {
        varint(out, d.steps.len() as u32);
        varint(out, d.loop_at.map_or(0, |l| l as u32 + 1));
        varint(out, d.release_at.map_or(0, |r| r as u32 + 1));
        for &(cents, frames) in &d.steps {
            out.extend_from_slice(&cents.to_le_bytes());
            out.push(frames);
        }
    }
}

/// ループ点で戻るときに復元する音色・パラメータ・テンポ・エンベロープ
/// （最後に書かれた値だけを、書かれた順に）。
fn restore_block(song: &Song, loop_tick: u64) -> Vec<u8> {
    #[derive(PartialEq)]
    enum Key {
        Tone(u8),
        Param(u8, u16),
        Tempo,
        Envelope(u8),
        Vibrato(u8),
        Detune(u8),
        Arp(u8),
        Wave(u8),
        FmPatch(u8),
        Duty(u8),
    }
    let mut last: Vec<(Key, usize)> = Vec::new();
    for (i, e) in song.events.iter().enumerate() {
        if e.tick >= loop_tick {
            break;
        }
        let k = match e.kind {
            EventKind::Tone(_) => Key::Tone(e.track),
            EventKind::Param { id, .. } => Key::Param(e.track, id),
            EventKind::Tempo(_) => Key::Tempo,
            EventKind::Envelope(_) => Key::Envelope(e.track),
            EventKind::Vibrato(_) => Key::Vibrato(e.track),
            EventKind::Detune(_) => Key::Detune(e.track),
            EventKind::Arp(_) => Key::Arp(e.track),
            EventKind::Wave(_) => Key::Wave(e.track),
            EventKind::FmPatch(_) => Key::FmPatch(e.track),
            EventKind::Duty(_) => Key::Duty(e.track),
            _ => continue,
        };
        last.retain(|(x, _)| *x != k);
        last.push((k, i));
    }
    let mut out = Vec::new();
    let mut target = 0u8;
    for (_, i) in last {
        let e = &song.events[i];
        if !matches!(e.kind, EventKind::Tempo(_)) && e.track != target {
            out.push(ext_byte(ext::CHANNEL));
            out.push(e.track);
            target = e.track;
        }
        match e.kind {
            EventKind::Tone(v) => push_tone(&mut out, v),
            EventKind::Param { id, value } => {
                out.push(ext_byte(ext::PARAM));
                varint(&mut out, id as u32);
                varint(&mut out, value);
            }
            EventKind::Tempo(v) => push_tempo(&mut out, v),
            EventKind::Envelope(v) => {
                out.push(ext_byte(ext::ENVELOPE));
                out.push(v);
            }
            EventKind::Vibrato(v) => {
                out.push(ext_byte(ext::VIBRATO));
                out.push(v.map_or(0, |i| i + 1));
            }
            EventKind::Detune(v) => {
                out.push(ext_byte(ext::DETUNE));
                out.push(v.map_or(0, |i| i + 1));
            }
            EventKind::Arp(v) => {
                out.push(ext_byte(ext::ARP));
                out.push(v.map_or(0, |i| i + 1));
            }
            EventKind::Wave(v) => {
                out.push(ext_byte(ext::WAVE));
                out.push(v);
            }
            EventKind::FmPatch(v) => {
                out.push(ext_byte(ext::PATCH));
                out.push(v);
            }
            EventKind::Duty(v) => {
                out.push(ext_byte(ext::DUTY));
                out.push(v.map_or(0, |i| i + 1));
            }
            _ => {}
        }
    }
    out
}

/// テンポ（1/1000 BPM）の命令を書く。整数の BPM なら短い `TEMPO`、小数なら `TEMPO_FINE`。
fn push_tempo(out: &mut Vec<u8>, milli: u32) {
    if milli % 1000 == 0 {
        out.push(ext_byte(ext::TEMPO));
        varint(out, milli / 1000);
    } else {
        out.push(ext_byte(ext::TEMPO_FINE));
        varint(out, milli);
    }
}

fn push_tone(out: &mut Vec<u8>, v: u8) {
    if v < 31 {
        out.push((op::TONE << 5) | v);
    } else {
        out.push((op::TONE << 5) | 31);
        out.push(v);
    }
}

/// トラック1本のイベントを中間表現にする。
fn track_ops(
    song: &Song,
    track: u8,
    unit: u64,
    loop_tick: Option<u64>,
) -> Result<Vec<Abs>, EncodeError> {
    let evs: Vec<_> = song.events.iter().filter(|e| e.track == track).collect();
    let mut out = Vec::new();
    let mut cur = 0u64;
    // 最後に書いた音色（初めは曲の既定の音色）。`@duty off` で戻す
    let mut tone_set = song.default_tone;
    let mut loop_done = loop_tick.is_none();
    let wait_to = |out: &mut Vec<Abs>, cur: &mut u64, t: u64| -> Result<(), EncodeError> {
        if t > *cur {
            let units = u32::try_from((t - *cur) / unit).map_err(|_| EncodeError::TooLong)?;
            out.push(Abs::Wait(units));
            *cur = t;
        }
        Ok(())
    };
    let mut i = 0;
    while i < evs.len() {
        let e = evs[i];
        if !loop_done {
            if let Some(l) = loop_tick {
                if e.tick >= l {
                    wait_to(&mut out, &mut cur, l)?;
                    out.push(Abs::Loop);
                    loop_done = true;
                }
            }
        }
        // 曲の終わりちょうどの NoteOff は要らない（終わりでは全チャンネルを止めるか、ループでリセットする）
        if e.kind == EventKind::NoteOff && e.tick >= song.length_ticks {
            i += 1;
            continue;
        }
        wait_to(&mut out, &mut cur, e.tick)?;
        match e.kind {
            EventKind::NoteOff => {
                // 同じ tick の次のイベントが NoteOn なら、鳴らし直し（NOTE）にまとめる
                let next_on =
                    evs.get(i + 1)
                        .filter(|n| n.tick == e.tick)
                        .and_then(|n| match n.kind {
                            EventKind::NoteOn { key, vel } => Some((key, vel)),
                            _ => None,
                        });
                if let Some((key, vel)) = next_on {
                    out.push(Abs::Volume(vel));
                    out.push(Abs::Note { key, legato: false });
                    i += 2;
                    continue;
                }
                out.push(Abs::Off);
            }
            EventKind::NoteOn { key, vel } => {
                out.push(Abs::Volume(vel));
                // NoteOff を挟まない NoteOn は、音源には note_on だけを送る（鳴っていればレガート）。
                // 直前が NoteOff か曲の頭なら鳴っていないので、短く書ける NOTE（off + on）でよい。
                // ループ点は鳴っている音を止めないので、またいで調べる。
                let legato = out
                    .iter()
                    .rev()
                    .find(|a| matches!(a, Abs::Note { .. } | Abs::Off))
                    .is_some_and(|a| matches!(a, Abs::Note { .. }));
                out.push(Abs::Note { key, legato });
            }
            EventKind::Tempo(v) => out.push(Abs::Tempo(v)),
            EventKind::Tone(v) => {
                tone_set = v;
                out.push(Abs::Tone(v));
            }
            EventKind::Param { id, value } => out.push(Abs::Param(id, value)),
            EventKind::Envelope(v) => out.push(Abs::Envelope(v)),
            EventKind::Vibrato(v) => out.push(Abs::Vibrato(v)),
            EventKind::Detune(v) => out.push(Abs::Detune(v)),
            EventKind::Arp(v) => out.push(Abs::Arp(v)),
            EventKind::Wave(v) => out.push(Abs::Wave(v)),
            EventKind::FmPatch(v) => out.push(Abs::FmPatch(v)),
            EventKind::Portamento { cents, frames } => out.push(Abs::Portamento { cents, frames }),
            EventKind::Chord { .. } => return Err(EncodeError::Chord),
            EventKind::Shot { .. } => return Err(EncodeError::Shot),
            EventKind::Duty(v) => {
                out.push(Abs::Duty(v));
                if v.is_none() {
                    // 解除では、最後に書いた音色へ戻す（`Sequencer` は覚えないので、音色の命令を続ける）
                    out.push(Abs::Tone(tone_set));
                }
            }
        }
        i += 1;
    }
    if !loop_done {
        if let Some(l) = loop_tick {
            wait_to(&mut out, &mut cur, l)?;
            out.push(Abs::Loop);
        }
    }
    Ok(out)
}

/// 中間表現を命令のバイト列（トークン）にする。デコーダの状態をなぞりながら短い形を選ぶ。
fn tokenize(abs: &[Abs], restore: &[u8]) -> Vec<Token> {
    let mut st = DecState {
        last_key: INITIAL_KEY,
        last_wait: 0,
        vel: DEFAULT_VOLUME,
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < abs.len() {
        let entry = st;
        let mut bytes = Vec::new();
        let mut barrier = false;
        match abs[i] {
            Abs::Volume(v) => {
                if v != st.vel {
                    bytes.push((op::VOLUME << 5) | (v & 15));
                    st.vel = v;
                }
            }
            Abs::Note { key, legato } => {
                let d = key as i32 - st.last_key as i32;
                let rel = (-16..=15).contains(&d);
                let next_wait = match abs.get(i + 1) {
                    Some(Abs::Wait(w)) => Some(*w),
                    _ => None,
                };
                if rel && !legato && next_wait.is_some_and(|w| w == st.last_wait && w > 0) {
                    bytes.push((op::NOTE_WAIT << 5) | (d + 16) as u8);
                    i += 1; // 待ちも含めた
                } else if rel {
                    let o = if legato { op::LEGATO_REL } else { op::NOTE_REL };
                    bytes.push((o << 5) | (d + 16) as u8);
                } else {
                    bytes.push(ext_byte(if legato {
                        ext::LEGATO_ABS
                    } else {
                        ext::NOTE_ABS
                    }));
                    bytes.push(key);
                }
                st.last_key = key;
            }
            Abs::Off => match abs.get(i + 1) {
                Some(Abs::Wait(w)) if (1..=31).contains(w) => {
                    bytes.push((op::OFF_WAIT << 5) | *w as u8);
                    st.last_wait = *w;
                    i += 1;
                }
                _ => bytes.push(op::OFF_WAIT << 5),
            },
            Abs::Wait(w) => {
                if (1..=32).contains(&w) {
                    bytes.push((op::WAIT << 5) | (w - 1) as u8);
                } else {
                    bytes.push(ext_byte(ext::WAIT_LONG));
                    varint(&mut bytes, w);
                }
                st.last_wait = w;
            }
            Abs::Tone(v) => push_tone(&mut bytes, v),
            Abs::Param(id, v) => {
                bytes.push(ext_byte(ext::PARAM));
                varint(&mut bytes, id as u32);
                varint(&mut bytes, v);
            }
            Abs::Tempo(v) => push_tempo(&mut bytes, v),
            Abs::Envelope(v) => {
                bytes.push(ext_byte(ext::ENVELOPE));
                bytes.push(v);
            }
            Abs::Vibrato(v) => {
                bytes.push(ext_byte(ext::VIBRATO));
                bytes.push(v.map_or(0, |i| i + 1));
            }
            Abs::Detune(v) => {
                bytes.push(ext_byte(ext::DETUNE));
                bytes.push(v.map_or(0, |i| i + 1));
            }
            Abs::Arp(v) => {
                bytes.push(ext_byte(ext::ARP));
                bytes.push(v.map_or(0, |i| i + 1));
            }
            Abs::Wave(v) => {
                bytes.push(ext_byte(ext::WAVE));
                bytes.push(v);
            }
            Abs::FmPatch(v) => {
                bytes.push(ext_byte(ext::PATCH));
                bytes.push(v);
            }
            Abs::Duty(v) => {
                bytes.push(ext_byte(ext::DUTY));
                bytes.push(v.map_or(0, |i| i + 1));
            }
            Abs::Portamento { cents, frames } => {
                bytes.push(ext_byte(ext::PORTAMENTO));
                bytes.extend_from_slice(&cents.to_le_bytes());
                varint(&mut bytes, frames as u32);
            }
            Abs::Loop => {
                bytes.push(ext_byte(ext::LOOP));
                varint(&mut bytes, restore.len() as u32);
                bytes.extend_from_slice(restore);
                barrier = true;
            }
        }
        if !bytes.is_empty() {
            out.push(Token {
                bytes,
                entry,
                barrier,
            });
        }
        i += 1;
    }
    // 最後の待ちは要らない（曲の長さはヘッダーにある）
    while out
        .last()
        .is_some_and(|t| t.bytes.len() <= 6 && is_pure_wait(&t.bytes))
    {
        out.pop();
    }
    out
}

fn is_pure_wait(b: &[u8]) -> bool {
    match b.first() {
        Some(&x) if x >> 5 == op::WAIT => b.len() == 1,
        Some(&x) if x == ext_byte(ext::WAIT_LONG) => true,
        _ => false,
    }
}

/// 出力の1要素：生のトークンか、前の要素の並びへの参照。
struct Item {
    /// 入力トークンの範囲 [from, to)。
    from: usize,
    to: usize,
    /// 出力での開始バイト位置。
    offset: usize,
    len: usize,
    depth: usize,
    barrier: bool,
}

/// 後方参照で圧縮する。参照の対象は、入るときのデコーダの状態が同じで、
/// ループ点をまたがない、すでに出力した要素の並び。
fn compress(tokens: &[Token]) -> Vec<u8> {
    let window = if tokens.len() > 100_000 { 64 } else { 1024 };
    let mut out: Vec<u8> = Vec::new();
    let mut items: Vec<Item> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        // (節約できるバイト数, 先頭の要素, 要素数, 覆うトークン数)
        let mut best: Option<(usize, usize, usize, usize)> = None;
        if !tokens[i].barrier {
            let lo = items.len().saturating_sub(window);
            for k in lo..items.len() {
                if items[k].barrier || tokens[items[k].from].entry != tokens[i].entry {
                    continue;
                }
                let mut covered = 0; // トークン数
                let mut bytes = 0;
                let mut depth = 0;
                let mut m = k;
                while m < items.len() && !items[m].barrier {
                    let it = &items[m];
                    let span = it.to - it.from;
                    if i + covered + span > tokens.len() {
                        break;
                    }
                    let same = (0..span).all(|x| {
                        let a = &tokens[it.from + x];
                        let b = &tokens[i + covered + x];
                        !b.barrier && a.bytes == b.bytes
                    });
                    if !same {
                        break;
                    }
                    depth = depth.max(it.depth);
                    if depth + 1 > MAX_REF_DEPTH {
                        break;
                    }
                    covered += span;
                    bytes += it.len;
                    m += 1;
                    let dist = out.len() - items[k].offset;
                    let cost = 1 + varint_len(dist as u32) + varint_len(bytes as u32);
                    if bytes > cost && covered >= 2 {
                        let save = bytes - cost;
                        if best.is_none_or(|b| save > b.0) {
                            best = Some((save, k, m - k, covered));
                        }
                    }
                }
            }
        }
        let offset = out.len();
        match best {
            Some((_, k, count, covered)) => {
                let start = items[k].offset;
                let last = &items[k + count - 1];
                let len = last.offset + last.len - start;
                let depth = 1 + items[k..k + count]
                    .iter()
                    .map(|x| x.depth)
                    .max()
                    .unwrap_or(0);
                out.push(ext_byte(ext::REF));
                varint(&mut out, (offset - start) as u32);
                varint(&mut out, len as u32);
                items.push(Item {
                    from: i,
                    to: i + covered,
                    offset,
                    len: out.len() - offset,
                    depth,
                    barrier: false,
                });
                i += covered;
            }
            None => {
                out.extend_from_slice(&tokens[i].bytes);
                items.push(Item {
                    from: i,
                    to: i + 1,
                    offset,
                    len: tokens[i].bytes.len(),
                    depth: 0,
                    barrier: tokens[i].barrier,
                });
                i += 1;
            }
        }
    }
    out
}

/// 曲をイベント列バイナリにするときに使われないもの（トラックのミキサーの値・`#bus`・`#out`）があれば、その警告
/// （W0122。最初に見つけた値の位置）。
///
/// 何のためにあるか：PC のチップの音源はミキサーの値でチャンネルごとの音を作り変えるが、マイコンの音源
/// （`pikopiko_runtime`）はミキサーを持たず、知らないパラメータを読み飛ばす。変換そのものは止めずに、
/// マイコンでは PC と違う音になることを知らせる。`synths` は曲の音源を探す一覧（解析に使ったもの）。
pub fn ignored_mixer(
    song: &Song,
    synths: &[&crate::synth::SynthSpec],
) -> Option<crate::Diagnostic> {
    use crate::compiler::diagnostic::{codes, Diagnostic};
    use crate::msg;
    let spec = crate::synth::find(synths, &song.primary_synth().name)?;
    // チップの音源では、ミキサーの値は音源の一覧の後ろ（`mix.pan` から）に並ぶ
    let start = spec.param_index("mix.pan")?;
    let e = song
        .events
        .iter()
        .find(|e| matches!(e.kind, EventKind::Param { id, .. } if usize::from(id) >= start))?;
    Some(Diagnostic::warning(
        codes::BINARY_NO_MIXER,
        e.span,
        msg!("W0122-binary", synth = spec.name),
    ))
}
