//! 音源 `voice`（`#synth voice`、機能 `voice`）：合成の声（[`crate::voice`]）に、MML の旋律と歌詞（`#lyrics`）を歌わせる。
//!
//! 何のためにあるか：録音を使わない「架空の歌い手」を、曲の中の 1 つのパートとして鳴らすため（コーラス・掛け声・
//! ボコーダーのモジュレーター）。歌い方の計算は [`crate::voice::render`] と同じ部品（`voice::Singer`）を使い、
//! 音符が来るたびに 1 音節ずつ歌う。
//!
//! 約束：
//!
//! - 1 トラックが 1 人（単音）。音の高さは書いた音符のとおり（`o4 a` = 440Hz）。歌い手の値 `pitch`（ノート 60 を
//!   何 Hz で歌うか）は使わない。組み込みの声の向く高さは、`plain`（男声）が `o3` 前後、`sweet`・`genki`
//!   （女の子の声）が `o4` 前後（高すぎると、母音によって倍音がフォルマントに重なり大きさが揃わない）。
//! - 音色 `@0`〜`@2` は組み込みの声（`plain`・`sweet`・`genki`）で、選ぶと声の値が全部その声になる。`%名前=値` で
//!   1 つずつ上書きできる（値は整数。単位はパラメータの説明）。
//! - 音節は翻訳がパラメータ `lyric` で音符の直前に渡す（`compiler::song::lyrics`。手では書かない）。音節を
//!   受け取らなかった音符は、前の音節の母音（初めは「あ」）で歌う。`&` でつないだ音符は音節を変えずに高さだけを動かす。
//! - 撥音「ん」の形（m・n・ŋ・鼻にかかった母音）は翻訳が次の音節から決めて番号に入れるので、音源は先を読まない。
//!   促音「っ」は前の音節の番号の印で、その音節の終わり（80ms か長さの 40% の短いほう）を閉鎖にし、
//!   次の音節の子音の閉鎖を飛ばす。
//! - 音節の長さは `lyric` の値の tick と今のテンポから求める（音節の終わりの区切りと音量の山に使う）。
//! - 鳴らす間はメモリを確保しない。声帯の倍音の表（`oq` ごと）は、曲が使う声と値を再生の前に知らされたとき
//!   （`Synth::prepare_tone`・`prepare_param`）に作る。知らされていない `oq` に途中で変えたときは、前の表のまま歌う。
//! - PC だけの音源（マイコン向けのランタイムにはない）。

use std::boxed::Box;
use std::vec;
use std::vec::Vec;

use crate::compiler::song::lyrics;
use crate::synth::{numbered_tones, ParamInfo, Scope, Synth, SynthSpec, ToneInfo};
use crate::voice::{
    closure_secs, harmonics, sokuon_closure_at, Consonant, Frame, Nasal, Singer, VoiceParams,
    Vowel, PRESETS,
};

/// このモジュールの文の表（`locales/synths-voice-*.ftl`）。
pub(crate) mod text_table {
    use crate::text::{Catalog, Seg};
    include!(concat!(env!("OUT_DIR"), "/text-voice.rs"));
}

/// トラック数の上限（同時に歌える人数）。
const MAX_TRACKS: usize = 8;
/// 音が切れてから声を消し終えるまで（秒）。これを過ぎたトラックは計算を止める。
const RELEASE_SECS: f32 = 0.3;

/// 声の値の数（`pitch` を除く）。
const VALUES: usize = 17;

/// 声の値の、`%名前` の整数への倍率（`値 = 整数 / 倍率`）。並びは [`OWN`] の 1 番目から。
const SCALES: [(&str, f32); VALUES] = [
    ("tract", 100.0),
    ("oq", 100.0),
    ("breath", 1000.0),
    ("bright", 100.0),
    ("jitter", 1000.0),
    ("shimmer", 1000.0),
    ("vib", 1.0),
    ("vrate", 10.0),
    ("vdelay", 1000.0),
    ("cons", 100.0),
    ("smooth", 100.0),
    ("drift", 1.0),
    ("presence", 1.0),
    ("swell", 100.0),
    ("ring", 1.0),
    ("air", 1.0),
    ("high", 100.0),
];

/// パラメータ `lyric` の番号（0）。声の値は 1 から。
const LYRIC: usize = 0;

const fn p(name: &'static str, min: u32, max: u32, default: u32) -> ParamInfo {
    ParamInfo {
        name,
        min,
        max,
        default,
        scope: Scope::Track,
    }
}

/// 音源の自分のパラメータ：歌詞の音節 `lyric` と、声の値（[`crate::voice::PARAMS`] の範囲を整数にしたもの。
/// `pitch` は使わないので持たない）。
const OWN: &[ParamInfo] = &[
    p("lyric", 0, u32::MAX, 0),
    p("tract", 60, 180, 100),
    p("oq", 30, 90, 50),
    p("breath", 0, 200, 12),
    p("bright", 0, 95, 90),
    p("jitter", 0, 50, 7),
    // 名前はミキサーのシマー（リバーブ）と重ならないよう `shim`
    p("shim", 0, 200, 40),
    p("vib", 0, 200, 35),
    p("vrate", 0, 120, 55),
    p("vdelay", 0, 2000, 180),
    p("cons", 0, 300, 100),
    p("smooth", 0, 100, 0),
    p("drift", 0, 30, 0),
    p("presence", 0, 12, 0),
    p("swell", 0, 100, 0),
    p("ring", 0, 24, 0),
    p("air", 0, 30, 0),
    // 後から足した値は末尾に（前の値の番号を変えない）
    p("high", 0, 100, 0),
];

const TONES: [ToneInfo; 3] = numbered_tones::<3>();

/// `#synth voice` の説明。
pub const VOICE: SynthSpec = SynthSpec {
    texts: text_table::CATALOGS,
    name: "voice",
    aliases: &[],
    max_tracks: MAX_TRACKS,
    polyphony: 1,
    tones: &TONES,
    default_tone: 0,
    unpitched_tones: &[],
    duty_tones: false,
    wave_memory: false,
    fm_patches: false,
    params: chip_params!(OWN),
    options: &[],
    presets: &[],
    knobs: &[],
    tone_files: &[],
    check_sample: None,
    check_wavetable: None,
    // C2（65Hz）〜C6（1047Hz）：声帯の音の高さとして自然に聞こえる範囲
    key_range: |_| (36, 84),
    create: |_, sr, n| {
        chip_create!(
            Box::new(VoiceSynth::new(sr, n.min(MAX_TRACKS))),
            OWN.len(),
            n,
            sr
        )
    },
};

/// 声の値（[`VoiceParams`]）を整数の並びにする（`pitch` を除く）。
fn to_ints(v: &VoiceParams) -> [u32; VALUES] {
    let mut out = [0; VALUES];
    for (o, (key, scale)) in out.iter_mut().zip(SCALES) {
        *o = (v.get(key).unwrap_or(0.0) * scale).round() as u32;
    }
    out
}

/// 整数の並びから声の値を作る（範囲に収めてから）。`pitch` は C4 の周波数にし、書いた音符の高さで歌う。
fn from_ints(ints: &[u32; VALUES]) -> VoiceParams {
    let mut v = VoiceParams::default();
    for (k, (key, scale)) in SCALES.iter().enumerate() {
        let info = OWN[k + 1];
        let x = ints[k].clamp(info.min, info.max) as f32 / scale;
        // 範囲は `PARAMS` を整数にしたものなので、ここで外れることはない
        let _ = v.set(key, x);
    }
    v.pitch = C4_HZ;
    v
}

/// ノート 60（C4）の周波数。
const C4_HZ: f32 = 261.625_57;

/// 組み込みの声の整数の並び（`@0`〜`@2`）。
fn preset_ints() -> [[u32; VALUES]; 3] {
    let mut out = [[0; VALUES]; 3];
    for (o, (name, _)) in out.iter_mut().zip(PRESETS) {
        *o = to_ints(&VoiceParams::preset(name).unwrap_or_default());
    }
    out
}

/// 音節の番号を歌う音にする：（子音、母音、拗音か、促音で終わるか）。番号の並びは `compiler::song::lyrics`。
///
/// 歌詞の読み方（かな）と合成の声の音素は 1 対 1 ではないので、ここで直す：し・ち・つ・ふ・じ（ぢ）は子音の
/// 行の番号のまま、本来の音 sh・ch・ts・ɸ・j で歌う。拗音は子音＋「い」の口の形の滑り（しゃ・ちゃ・じゃ は
/// sh・ch・j の子音だけ）。撥音の鼻にかかった母音は、前の音節の母音 `prev` の口の形を使う。
fn syllable_of(code: u8, prev: Vowel) -> Option<(Consonant, Vowel, bool, bool)> {
    const VOWEL: [Vowel; 5] = [Vowel::A, Vowel::I, Vowel::U, Vowel::E, Vowel::O];
    let sokuon = lyrics::has_sokuon(code);
    let (consonant, vowel, palatal) = match lyrics::mora(code)? {
        lyrics::Mora::Plain { cons, vowel } => {
            let c = match (cons, vowel) {
                (7, 1) => Consonant::Sh,
                (3, 1) => Consonant::Ch,
                (3, 2) => Consonant::Ts,
                (8, 2) => Consonant::F,
                (12, 1) => Consonant::J,
                _ => [
                    Consonant::None,
                    Consonant::K,
                    Consonant::G,
                    Consonant::T,
                    Consonant::R,
                    Consonant::N,
                    Consonant::M,
                    Consonant::S,
                    Consonant::H,
                    Consonant::Y,
                    Consonant::W,
                    Consonant::D,
                    Consonant::Z,
                    Consonant::B,
                    Consonant::P,
                ][usize::from(cons)],
            };
            (c, VOWEL[usize::from(vowel)], false)
        }
        lyrics::Mora::Youon { row, vowel } => {
            // `lyrics::YOUON` の並び（ky gy sh ch ny hy my ry by py j）
            let (c, palatal) = [
                (Consonant::K, true),
                (Consonant::G, true),
                (Consonant::Sh, false),
                (Consonant::Ch, false),
                (Consonant::N, true),
                (Consonant::H, true),
                (Consonant::M, true),
                (Consonant::R, true),
                (Consonant::B, true),
                (Consonant::P, true),
                (Consonant::J, false),
            ][usize::from(row)];
            (c, VOWEL[usize::from(vowel)], palatal)
        }
        lyrics::Mora::Nasal(kind) => {
            let n = [Nasal::M, Nasal::N, Nasal::Ng, Nasal::Nasalized][usize::from(kind)];
            (Consonant::MoraicNasal(n), prev, false)
        }
    };
    Some((consonant, vowel, palatal, sokuon))
}

/// 声帯の倍音の表（`voice::harmonics`。倍音ごとの複素の振幅）。
type Harmonics = Box<[(f32, f32)]>;

/// 1 人の歌い手。
struct Channel {
    singer: Singer,
    /// `%名前` の整数の値（`pitch` を除く声の値）。
    ints: [u32; VALUES],
    /// 次に鳴らす音の音節（`lyric` の値。鳴らしたら 0 に戻す）。
    pending: u32,
    /// 今の音節。
    consonant: Consonant,
    vowel: Vowel,
    key: u8,
    cents_q8: i32,
    vel: u8,
    /// 音符が鳴っている間か（`note_on` から `note_off` まで）。
    sounding: bool,
    /// 声を出しているか（音が切れた後、消し終えるまでを含む）。
    active: bool,
    /// 音節の頭からの秒・音節の長さ（秒。分からなければ無限）。
    tin: f32,
    seconds: f32,
    /// 音が切れてからの秒（`sounding` でないとき）。
    since_end: f32,
    /// 歌い出しの音節か・次の音節へつながるか。
    first: bool,
    legato_next: bool,
    /// 拗音か。
    palatal: bool,
    /// 今の音節が促音で終わるか（次の音節は子音の閉鎖を飛ばす）。
    sokuon: bool,
    /// 促音の閉鎖が始まる秒（音節の頭から。促音でなければ無限）・子音の頭から飛ばす秒。
    closure_at: f32,
    skip: f32,
}

impl Channel {
    fn target(&self) -> f32 {
        self.key as f32 + self.cents_q8 as f32 / 25_600.0
    }

    /// 1 サンプル歌って進める（声を出していなければ呼ばない）。音量 `v` を掛ける。確保しない。
    fn step(&mut self, dt: f32) -> f32 {
        let frame = Frame {
            consonant: self.consonant,
            vowel: self.vowel,
            target: self.target(),
            tin: self.tin,
            seconds: self.seconds,
            ended: !self.sounding,
            since_end: self.since_end,
            first: self.first,
            legato_next: self.legato_next,
            palatal: self.palatal,
            closure_at: self.closure_at,
            skip: self.skip,
        };
        let s = self.singer.sample(&frame) * f32::from(self.vel.min(15)) / 15.0;
        self.tin += dt;
        if !self.sounding {
            self.since_end += dt;
            if self.since_end > RELEASE_SECS {
                self.active = false;
            }
        }
        s
    }
}

/// `#synth voice` の実体。トラックの声（モノラル、中央）を足して出す。
pub struct VoiceSynth {
    sample_rate: u32,
    presets: [[u32; VALUES]; 3],
    /// `oq`（%）ごとの声帯の倍音の表（30〜90 の 61 個。作ったものだけ）。
    tables: Vec<Option<Harmonics>>,
    channels: Vec<Channel>,
    /// 今のテンポ（BPM。音節の長さを tick から秒にする）。
    bpm: f32,
}

impl VoiceSynth {
    /// `channels` 人分を作る（組み込みの `plain` の倍音の表をここで作る）。
    pub fn new(sample_rate: u32, channels: usize) -> Self {
        let sample_rate = sample_rate.max(8000);
        let presets = preset_ints();
        let mut tables: Vec<Option<Harmonics>> = vec![None; 61];
        let first = from_ints(&presets[0]);
        let harm = harmonics(first.open_q);
        let channels = (0..channels.min(MAX_TRACKS))
            .map(|i| {
                let mut singer =
                    Singer::with_harmonics(&first, sample_rate, harm.clone(), Vowel::A, 60.0, 60.0);
                singer.reseed(i as u32);
                Channel {
                    singer,
                    ints: presets[0],
                    pending: 0,
                    consonant: Consonant::None,
                    vowel: Vowel::A,
                    key: 60,
                    cents_q8: 0,
                    vel: 15,
                    sounding: false,
                    active: false,
                    tin: 0.0,
                    seconds: f32::INFINITY,
                    since_end: 0.0,
                    first: true,
                    legato_next: false,
                    palatal: false,
                    sokuon: false,
                    closure_at: f32::INFINITY,
                    skip: 0.0,
                }
            })
            .collect();
        tables[Self::table_index(presets[0][1])] = Some(harm.into_boxed_slice());
        VoiceSynth {
            sample_rate,
            presets,
            tables,
            channels,
            bpm: 120.0,
        }
    }

    fn table_index(oq: u32) -> usize {
        (oq.clamp(30, 90) - 30) as usize
    }

    /// `oq`（%）の倍音の表を作っておく（確保する。再生の前だけ）。
    fn prepare_oq(&mut self, oq: u32) {
        let i = Self::table_index(oq);
        if self.tables[i].is_none() {
            self.tables[i] = Some(harmonics(oq.clamp(30, 90) as f32 / 100.0).into_boxed_slice());
        }
    }

    /// トラック `ch` の声の値を歌い手へ写す（`oq` の表があれば差し替える）。確保しない。
    fn apply(&mut self, ch: usize) {
        let Some(c) = self.channels.get_mut(ch) else {
            return;
        };
        c.singer.set_params(&from_ints(&c.ints));
        if let Some(t) = &self.tables[Self::table_index(c.ints[1])] {
            c.singer.set_harmonics(t);
        }
    }
}

impl Synth for VoiceSynth {
    fn channels(&self) -> usize {
        self.channels.len()
    }

    fn reset(&mut self) {
        for (i, c) in self.channels.iter_mut().enumerate() {
            c.ints = self.presets[0];
            c.pending = 0;
            c.consonant = Consonant::None;
            c.vowel = Vowel::A;
            c.key = 60;
            c.cents_q8 = 0;
            c.vel = 15;
            c.sounding = false;
            c.active = false;
            c.palatal = false;
            c.sokuon = false;
            c.closure_at = f32::INFINITY;
            c.skip = 0.0;
            c.singer.reseed(i as u32);
        }
        for ch in 0..self.channels.len() {
            self.apply(ch);
        }
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        let Some(p) = self.presets.get(usize::from(tone)).copied() else {
            return;
        };
        if let Some(c) = self.channels.get_mut(ch) {
            c.ints = p;
            self.apply(ch);
        }
    }

    fn prepare_tone(&mut self, tone: u8) {
        if let Some(p) = self.presets.get(usize::from(tone)) {
            let oq = p[1];
            self.prepare_oq(oq);
        }
    }

    fn prepare_param(&mut self, _ch: usize, param: u16, value: u32) {
        if usize::from(param) == 2 {
            self.prepare_oq(value);
        }
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        let i = usize::from(param);
        let Some(c) = self.channels.get_mut(ch) else {
            return;
        };
        if i == LYRIC {
            c.pending = value;
        } else if let Some(slot) = c.ints.get_mut(i - 1) {
            *slot = value;
            self.apply(ch);
        }
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        let c = self.channels.get(ch)?;
        match usize::from(param) {
            LYRIC => Some(c.pending),
            i => c.ints.get(i - 1).copied(),
        }
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        let bpm = self.bpm;
        let Some(c) = self.channels.get_mut(ch) else {
            return;
        };
        c.key = key;
        c.vel = vel;
        if c.sounding {
            // `&` でつないだ音：音節はそのまま、高さだけを動かす
            return;
        }
        let (code, legato_next, ticks) = lyrics::decode(c.pending);
        c.pending = 0;
        let (consonant, vowel, palatal, sokuon) =
            syllable_of(code, c.vowel).unwrap_or((Consonant::None, c.vowel, false, false));
        // 前の音節が促音で閉じていれば、子音の閉鎖を飛ばして拍の頭で破裂させる
        c.skip = if c.sokuon {
            closure_secs(consonant)
        } else {
            0.0
        };
        c.consonant = consonant;
        c.vowel = vowel;
        c.palatal = palatal;
        c.sokuon = sokuon;
        c.legato_next = legato_next;
        c.seconds = if ticks == 0 {
            f32::INFINITY
        } else {
            ticks as f32 / crate::PPQ as f32 * 60.0 / bpm.max(1.0)
        };
        c.closure_at = if sokuon {
            sokuon_closure_at(c.seconds)
        } else {
            f32::INFINITY
        };
        c.first = !c.active;
        if c.first {
            let note = c.target();
            c.singer.restart(vowel, note);
            c.singer.set_mean_note(note);
        }
        c.tin = 0.0;
        c.since_end = 0.0;
        c.sounding = true;
        c.active = true;
    }

    fn note_off(&mut self, ch: usize) {
        if let Some(c) = self.channels.get_mut(ch) {
            if c.sounding {
                c.sounding = false;
                c.since_end = 0.0;
            }
        }
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if let Some(c) = self.channels.get_mut(ch) {
            c.vel = vel;
        }
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        if let Some(c) = self.channels.get_mut(ch) {
            c.cents_q8 = cents_q8;
        }
    }

    fn set_tempo(&mut self, bpm_milli: u32) {
        self.bpm = bpm_milli as f32 / 1000.0;
    }

    fn next_tracks(&mut self, _audible: u32, out: &mut [[f32; 2]]) -> bool {
        let dt = 1.0 / self.sample_rate as f32;
        for (c, o) in self.channels.iter_mut().zip(out.iter_mut()) {
            if !c.active {
                *o = [0.0; 2];
                continue;
            }
            let s = c.step(dt);
            *o = [s, s];
        }
        true
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        let mut out = [0.0; 2];
        let dt = 1.0 / self.sample_rate as f32;
        for (i, c) in self.channels.iter_mut().enumerate() {
            if !c.active {
                continue;
            }
            let s = c.step(dt);
            if audible & (1 << i) != 0 {
                out[0] += s;
                out[1] += s;
            }
        }
        out
    }

    fn tail_frames(&self) -> u32 {
        if self.channels.iter().any(|c| c.active) {
            (RELEASE_SECS * self.sample_rate as f32) as u32 + 1
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 歌詞の 1 音節を読んで、歌う音にする。
    fn sound(text: &str) -> (Consonant, Vowel, bool, bool) {
        let chars: Vec<char> = text.chars().collect();
        let codes = lyrics::parse_text(&chars, 0, 1).unwrap();
        syllable_of(codes[0].0, Vowel::O).unwrap()
    }

    #[test]
    fn kana_become_the_proper_sounds() {
        // し・ち・つ・ふ・じ は本来の音
        assert_eq!(sound("し").0, Consonant::Sh);
        assert_eq!(sound("ち").0, Consonant::Ch);
        assert_eq!(sound("つ").0, Consonant::Ts);
        assert_eq!(sound("ふ").0, Consonant::F);
        assert_eq!(sound("じ").0, Consonant::J);
        assert_eq!(sound("ぢ").0, Consonant::J);
        assert_eq!(sound("づ").0, Consonant::Z);
        // ほかの行はそのまま
        assert_eq!(sound("さ").0, Consonant::S);
        assert_eq!(sound("た").0, Consonant::T);
        assert_eq!(sound("は").0, Consonant::H);
        assert_eq!(sound("だ").0, Consonant::D);
        assert_eq!(sound("ぱ").0, Consonant::P);
        // 拗音：きゃ は k ＋滑り、しゃ・ちゃ・じゃ は sh・ch・j だけ
        assert_eq!(sound("きゃ"), (Consonant::K, Vowel::A, true, false));
        assert_eq!(sound("しょ"), (Consonant::Sh, Vowel::O, false, false));
        assert_eq!(sound("ちゅ"), (Consonant::Ch, Vowel::U, false, false));
        assert_eq!(sound("じゃ"), (Consonant::J, Vowel::A, false, false));
        assert_eq!(sound("りょ"), (Consonant::R, Vowel::O, true, false));
        // 促音の印、撥音は前の母音
        assert_eq!(sound("かっ"), (Consonant::K, Vowel::A, false, true));
        assert_eq!(
            sound("ん"),
            (
                Consonant::MoraicNasal(Nasal::Nasalized),
                Vowel::O,
                false,
                false
            )
        );
        assert!(syllable_of(0, Vowel::A).is_none());
    }

    #[test]
    fn values_table_matches_the_parameters() {
        // `SCALES` と `OWN`（`lyric` の後）の名前は同じ並び（周期ごとの音量の揺れだけ `shim`）
        for (k, (key, _)) in SCALES.iter().enumerate() {
            let name = OWN[k + 1].name;
            assert!(
                name == *key || (*key == "shimmer" && name == "shim"),
                "{key} {name}"
            );
        }
        assert_eq!(OWN.len(), VALUES + 1);
    }
}
