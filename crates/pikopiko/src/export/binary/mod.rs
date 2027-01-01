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
//!
//! 流れ：トラックごとにイベントを中間表現にし（`events`）、命令のバイト列（トークン）にして（`tokens`）、
//! 後方参照で縮める（`compress`）。ヘッダー・表・拡張ヘッダーのブロックはここで書く。

use pikopiko_runtime::binary::{
    ext, ext_byte, op, synth_id, EXT_BLOCK_DUTIES, EXT_BLOCK_FM_PATCHES, EXT_BLOCK_PCM_BANK,
    EXT_BLOCK_SYNTHS, EXT_BLOCK_WAVES, FLAG_EXTENSIONS, FLAG_FRAME_50, FLAG_LOOP, FLAG_MARKERS,
    INITIAL_KEY, MAX_ARPS, MAX_DETUNES, MAX_DUTIES, MAX_ENVELOPES, MAX_FM_PATCHES, MAX_MARKERS,
    MAX_PCM_BANK, MAX_REF_DEPTH, MAX_SYNTH_NAME, MAX_TRACKS, MAX_VIBRATOS, MAX_WAVES, VERSION,
};

use pikopiko_runtime::rack::NO_SYNTH;

use pikopiko_runtime::{PATCH_LEN, WAVE_LEN};

use crate::compiler::song::{EventKind, Meter, Song, VolumeEnvelope, DEFAULT_VOLUME};

mod compress;
mod events;
mod tokens;

use compress::*;
use events::*;
use tokens::*;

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
    /// 範囲つきの `#synth` の曲（音源の組み合わせ）で、バス・出口（`#bus`・`#out`）を使っている。範囲つきの曲の
    /// バス・出口は PC の曲全体のミキサーで鳴らし、ランタイムの音源の束（`Rack`）はミキサーを持たない。
    SynthBus,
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
            EncodeError::SynthBus => "err-encode-synth-bus",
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

/// 曲の `pcm` の音源ごとの録音の表（音源の番号と表のバイト列。`#sample` の録音のない音源は入れない）。
/// 大きすぎれば [`EncodeError::PcmBankTooLarge`]。`Player` と同じ変換（`synth::pcm::bank_for`）で作るので、
/// 同じ音になる。音源の番号は `Song::synths` の順（音源の割り当て表の番号と同じ）。
fn pcm_banks(song: &Song) -> Result<Vec<(u8, Vec<u8>)>, EncodeError> {
    #[cfg(feature = "pcm")]
    {
        let mut out = Vec::new();
        for (i, cfg) in song.synths.iter().enumerate() {
            if cfg.name != crate::synth::pcm::PCM.name || cfg.samples.is_empty() {
                continue;
            }
            let bank = crate::synth::pcm::bank_for(cfg);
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

/// Encodes a song into the event-stream binary that `pikopiko_runtime::binary::Sequencer` plays on microcontrollers.
///
/// 曲をイベント列バイナリにする。
pub fn encode(song: &Song) -> Result<Vec<u8>, EncodeError> {
    encode_with_stats(song).map(|(b, _)| b)
}

/// 曲をイベント列バイナリにし、大きさの内訳も返す。
pub fn encode_with_stats(song: &Song) -> Result<(Vec<u8>, EncodeStats), EncodeError> {
    // 段に分けて書く：上限の検査（`validate`）→ 時間の単位（`time_unit`）→ トラックの命令列 →
    // ヘッダー（`write_header`）→ 表（音量エンベロープ・ビブラート・デチューン・アルペジオ）→ 拡張ヘッダーの
    // ブロック（`write_extensions`）→ トラックの長さと中身。誤りを返す順は段の順と同じ。
    validate(song)?;
    let n = song.tracks.len();
    // 範囲つきの `#synth` の曲（音源の組み合わせ）は、拡張ヘッダーに音源の割り当て表を置く
    let synth_table = song.has_synth_ranges();
    // 録音を鳴らす音源 `pcm` の録音の表（`#sample` の録音のある `pcm` ごとに 1 つ）
    let pcm_banks = pcm_banks(song)?;
    let unit = time_unit(song);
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

    // 波形（`@wave`）・音色エンベロープ（`@duty`）・FM の音色（`@fm`）・録音（`pcm`）を使う曲と、音源を
    // 組み合わせた曲は、拡張ヘッダーに表を置く
    let blocks = usize::from(!song.waves.is_empty())
        + usize::from(!song.duties.is_empty())
        + usize::from(synth_table)
        + usize::from(!song.fm_patches.is_empty())
        + pcm_banks.len();
    let mut out = Vec::new();
    write_header(&mut out, song, unit, length, loop_at, blocks > 0)?;
    // 表はいつも全部書く（使っていなければ件数 0）
    let env_start = out.len();
    write_env_table(&mut out, &song.envelopes);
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
        write_extensions(&mut out, song, blocks, synth_table, &pcm_banks);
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

/// 書く前に、バイナリの形に収まるかを確かめる（トラックがない・音源の割り当て表に入らない・各表の件数の上限）。
/// 誤りは見つけた順に 1 つだけ返す（順は形式の項目の順で、利用者に見える誤りを変えないよう固定している）。
fn validate(song: &Song) -> Result<(), EncodeError> {
    let n = song.tracks.len();
    if n == 0 {
        return Err(EncodeError::NoTracks);
    }
    if song.has_synth_ranges() {
        if let Some(c) = song
            .synths
            .iter()
            .find(|c| c.name.is_empty() || c.name.len() > MAX_SYNTH_NAME)
        {
            return Err(EncodeError::SynthName(c.name.clone()));
        }
        if (0..n).any(|t| song.is_mix_track(t)) {
            return Err(EncodeError::SynthBus);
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
    Ok(())
}

/// 時間の単位（tick）：イベント・曲の長さ・ループ点・マーカーのすべての tick の最大公約数（1 以上）。
/// バイナリの時間はこの単位の数で書くので、単位が大きいほど待ちの値が小さく、短く書ける。
fn time_unit(song: &Song) -> u64 {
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
    unit.max(1)
}

/// ヘッダーの頭を書く：版と flags、音源の番号、トラック数、時間の単位、長さ、ループ点、マーカーと拍子の表。
/// `length`・`loop_at` は単位の数。`extensions` は拡張ヘッダーを置くか（flags のビット）。
fn write_header(
    out: &mut Vec<u8>,
    song: &Song,
    unit: u64,
    length: u32,
    loop_at: Option<u32>,
    extensions: bool,
) -> Result<(), EncodeError> {
    // マーカーか 4/4 以外の拍子がある曲は、マーカーと拍子の表を書く（flags のビット 2）
    let has_markers = !song.markers.is_empty() || song.meter != Meter::default();
    let mut flags = if loop_at.is_some() { FLAG_LOOP } else { 0 };
    // 1 フレーム 1/50 秒の曲（`#frame 50`）は flags のビット 1 を立てる
    if song.frame_hz == 50 {
        flags |= FLAG_FRAME_50;
    }
    if has_markers {
        flags |= FLAG_MARKERS;
    }
    if extensions {
        flags |= FLAG_EXTENSIONS;
    }
    out.push((VERSION << 4) | flags);
    out.push(match song.primary_synth().name.as_str() {
        "basic" => synth_id::BASIC,
        "ay-3-8912" => synth_id::AY_3_8912,
        "ym2149" => synth_id::YM2149,
        _ => synth_id::OTHER,
    });
    out.push(song.tracks.len() as u8);
    varint(out, u32::try_from(unit).map_err(|_| EncodeError::TooLong)?);
    varint(out, length);
    if let Some(l) = loop_at {
        varint(out, l);
    }
    if has_markers {
        out.push(song.meter.num);
        out.push(song.meter.den);
        varint(out, song.markers.len() as u32);
        for m in &song.markers {
            varint(
                out,
                u32::try_from(m.tick / unit).map_err(|_| EncodeError::TooLong)?,
            );
        }
    }
    Ok(())
}

/// 拡張ヘッダーを書く：ブロックの数 `blocks`、続いてブロック（番号、長さ、中身）。波形表（`EXT_BLOCK_WAVES`）、
/// 音色エンベロープ表（`EXT_BLOCK_DUTIES`）、音源の割り当て表（`EXT_BLOCK_SYNTHS`）、FM 音色表
/// （`EXT_BLOCK_FM_PATCHES`）、録音の表（`EXT_BLOCK_PCM_BANK`、`pcm` の音源ごとに 1 つ）の順。使わない表は書かない。
fn write_extensions(
    out: &mut Vec<u8>,
    song: &Song,
    blocks: usize,
    synth_table: bool,
    pcm_banks: &[(u8, Vec<u8>)],
) {
    varint(out, blocks as u32);
    if !song.waves.is_empty() {
        let mut block = Vec::with_capacity(1 + song.waves.len() * WAVE_LEN);
        varint(&mut block, song.waves.len() as u32);
        for w in &song.waves {
            block.extend(w.iter().map(|&v| v as u8));
        }
        push_block(out, EXT_BLOCK_WAVES, &block);
    }
    if !song.duties.is_empty() {
        // 音量エンベロープ表と同じ形
        let mut block = Vec::new();
        write_env_table(&mut block, &song.duties);
        push_block(out, EXT_BLOCK_DUTIES, &block);
    }
    if synth_table {
        // 音源の数、音源ごとの名前、トラックごとの音源の番号（どの音源にも属さなければ NO_SYNTH）
        let mut block = Vec::new();
        varint(&mut block, song.synths.len() as u32);
        for c in &song.synths {
            varint(&mut block, c.name.len() as u32);
            block.extend_from_slice(c.name.as_bytes());
        }
        for t in 0..song.tracks.len() {
            block.push(song.synth_index(t).map_or(NO_SYNTH, |i| i as u8));
        }
        push_block(out, EXT_BLOCK_SYNTHS, &block);
    }
    if !song.fm_patches.is_empty() {
        // FM 音色表：音色の数、音色ごとの PATCH_LEN バイト
        let mut block = Vec::with_capacity(1 + song.fm_patches.len() * PATCH_LEN);
        varint(&mut block, song.fm_patches.len() as u32);
        for p in &song.fm_patches {
            block.extend_from_slice(p);
        }
        push_block(out, EXT_BLOCK_FM_PATCHES, &block);
    }
    for (synth, bank) in pcm_banks {
        // 録音の表：音源の番号と、`synth::pcm` の録音の表のバイト列
        let mut block = Vec::with_capacity(1 + bank.len());
        block.push(*synth);
        block.extend_from_slice(bank);
        push_block(out, EXT_BLOCK_PCM_BANK, &block);
    }
}

/// 拡張ヘッダーのブロックを 1 つ書く：番号 `id`、中身の長さ（可変長整数）、中身。
fn push_block(out: &mut Vec<u8>, id: u8, block: &[u8]) {
    out.push(id);
    varint(out, block.len() as u32);
    out.extend_from_slice(block);
}

/// 音量エンベロープ表を書く（音色エンベロープ表 `@duty` も同じ形）：件数、続いて件ごとに段の数・ループ点・
/// リリース点（どちらも位置 + 1、なければ 0）・段の値。
fn write_env_table(out: &mut Vec<u8>, table: &[VolumeEnvelope]) {
    varint(out, table.len() as u32);
    for e in table {
        varint(out, e.steps.len() as u32);
        varint(out, e.loop_at.map_or(0, |l| l as u32 + 1));
        varint(out, e.release_at.map_or(0, |r| r as u32 + 1));
        out.extend_from_slice(&e.steps);
    }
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

/// 曲をイベント列バイナリにするときに使われないもの（トラックのミキサーの値・`#bus`・`#out`）があれば、その警告
/// （W0122。最初に見つけた値の位置）。
///
/// 何のためにあるか：PC のチップの音源はミキサーの値でチャンネルごとの音を作り変えるが、マイコンの音源
/// （`pikopiko_runtime`）はミキサーを持たず、知らないパラメータを読み飛ばす。変換そのものは止めずに、
/// マイコンでは PC と違う音になることを知らせる。`synths` は曲の音源を探す一覧（解析に使ったもの）。
///
/// 効果音音源 `sfx` も同じ：マイコンの音源はパン（`pan`）と音量（`vol`）を含む合成エンジンのパラメータだけを
/// 読み、その一覧の後ろに足したトラックのミキサーの値（`trim`・`fader`・`comp`・`rev` など）を読み飛ばす。
pub fn ignored_mixer(
    song: &Song,
    synths: &[&crate::synth::SynthSpec],
) -> Option<crate::Diagnostic> {
    use crate::compiler::diagnostic::{codes, Diagnostic};
    use crate::msg;
    let spec = crate::synth::find(synths, &song.primary_synth().name)?;
    let start = mixer_param_start(spec)?;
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

/// 音源 `spec` のパラメータのうち、マイコンの音源が読み飛ばすトラックのミキサーの値の最初の番号。ミキサーの値を
/// 持たない音源は `None`。
fn mixer_param_start(spec: &crate::synth::SynthSpec) -> Option<usize> {
    // チップの音源では、ミキサーの値は音源の一覧の後ろ（`mix.pan` から）に並ぶ
    if let Some(i) = spec.param_index("mix.pan") {
        return Some(i);
    }
    // `sfx` では、合成エンジンの一覧（パンと音量を含む。マイコンでも効く）の後ろに並ぶ
    #[cfg(feature = "sfx")]
    if spec.name == crate::synth::sfx::SFX.name {
        return Some(crate::synth::sfx::id::COUNT);
    }
    None
}
