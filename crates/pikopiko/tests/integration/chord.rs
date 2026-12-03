//! 和音 `'c e g'4`：解析・展開・診断・再生・移調。
//!
//! 内蔵音源はすべて単音（`polyphony: 1`）なので、和音は誤り E0506 になる。
//! 和音を鳴らせる場合は、同時発音数を持つテスト用の音源で確かめる。

use std::sync::{Arc, Mutex};

use pikopiko::compiler::ast::Node;
use pikopiko::composer::edit::transpose;
use pikopiko::synth::{self, Synth, SynthConfig, SynthSpec, ToneInfo};
use pikopiko::{compile_with, CompileOptions, Dialect, EventKind, Player, Song};

/// 表記上の tick（全音符 = 1920）から内部の tick への倍率。
const S: u64 = pikopiko::NOTATION_SCALE as u64;

/// 音源に届いた呼び出しの記録。
#[derive(Debug, Clone, PartialEq, Eq)]
enum Call {
    On(u8),
    Off,
    Chord(Vec<u8>, bool),
}

static LOG: Mutex<Vec<Call>> = Mutex::new(Vec::new());

/// 呼び出しを記録するだけの音源。`chord_on` を実装するもの（`Poly`）と、既定の実装に任せるもの（`Mono`）。
struct Rec {
    own_chord: bool,
}

impl Synth for Rec {
    fn channels(&self) -> usize {
        1
    }
    fn reset(&mut self) {}
    fn set_tone(&mut self, _: usize, _: u8) {}
    fn set_param(&mut self, _: usize, _: u8, _: u32) {}
    fn note_on(&mut self, _: usize, key: u8, _: u8) {
        LOG.lock().unwrap().push(Call::On(key));
    }
    fn note_off(&mut self, _: usize) {
        LOG.lock().unwrap().push(Call::Off);
    }
    fn set_volume(&mut self, _: usize, _: u8) {}
    fn set_pitch(&mut self, _: usize, _: i32) {}
    fn next(&mut self, _: u32) -> [f32; 2] {
        [0.0, 0.0]
    }
    fn chord_on(&mut self, ch: usize, keys: &[u8], vel: u8, legato: bool) {
        if self.own_chord {
            LOG.lock().unwrap().push(Call::Chord(keys.to_vec(), legato));
        } else {
            // 既定の実装（トレイトの既定）と同じ呼び出し
            if legato {
                self.note_off(ch);
            }
            self.note_on(ch, keys[0], vel);
        }
    }
}

const fn spec(name: &'static str, polyphony: u8, own_chord: bool) -> SynthSpec {
    SynthSpec {
        texts: &[],
        name,
        aliases: &[],
        max_tracks: 1,
        polyphony,
        tones: &[ToneInfo { id: 0 }],
        default_tone: 0,
        unpitched_tones: &[],
        duty_tones: false,
        wave_memory: false,
        params: &[],
        options: &[],
        presets: &[],
        knobs: &[],
        tone_files: &[],
        check_sample: None,
        check_wavetable: None,
        key_range: |_| (0, 127),
        create: if own_chord {
            |_: &SynthConfig, _, _| Box::new(Rec { own_chord: true })
        } else {
            |_: &SynthConfig, _, _| Box::new(Rec { own_chord: false })
        },
    }
}

const POLY: SynthSpec = spec("poly", 4, true);
const MONO_DEFAULT: SynthSpec = spec("monodef", 4, false);

/// 既定の `chord_on` だけを持つ音源（トレイトの既定の実装を確かめる）。
struct Plain;
impl Synth for Plain {
    fn channels(&self) -> usize {
        1
    }
    fn reset(&mut self) {}
    fn set_tone(&mut self, _: usize, _: u8) {}
    fn set_param(&mut self, _: usize, _: u8, _: u32) {}
    fn note_on(&mut self, _: usize, key: u8, _: u8) {
        LOG.lock().unwrap().push(Call::On(key));
    }
    fn note_off(&mut self, _: usize) {
        LOG.lock().unwrap().push(Call::Off);
    }
    fn set_volume(&mut self, _: usize, _: u8) {}
    fn set_pitch(&mut self, _: usize, _: i32) {}
    fn next(&mut self, _: u32) -> [f32; 2] {
        [0.0, 0.0]
    }
}

fn synths() -> Vec<&'static SynthSpec> {
    let mut v: Vec<&SynthSpec> = synth::BUILTIN.to_vec();
    v.push(&POLY);
    v.push(&MONO_DEFAULT);
    v
}

fn poly(src: &str) -> Song {
    let synths = synths();
    let opts = CompileOptions {
        synths: &synths,
        ..CompileOptions::default()
    };
    let (song, d) = compile_with(&format!("#synth poly\nA {src}"), &opts);
    assert!(d.is_empty(), "{src}\n{d:?}");
    song.unwrap()
}

fn codes(src: &str) -> Vec<&'static str> {
    let synths = synths();
    let opts = CompileOptions {
        synths: &synths,
        ..CompileOptions::default()
    };
    compile_with(src, &opts).1.iter().map(|d| d.code).collect()
}

/// 音を鳴らすイベントを (tick, 音, legato) で。単音は 1 音、legato は false。
fn sounds(song: &Song) -> Vec<(u64, Vec<u8>, bool)> {
    song.events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::NoteOn { key, .. } => Some((e.tick, vec![key], false)),
            EventKind::Chord { keys, legato, .. } => {
                Some((e.tick, keys.as_slice().to_vec(), legato))
            }
            _ => None,
        })
        .collect()
}

fn offs(song: &Song) -> Vec<u64> {
    song.events
        .iter()
        .filter(|e| e.kind == EventKind::NoteOff)
        .map(|e| e.tick)
        .collect()
}

#[test]
fn 和音を解析する() {
    let (ast, d) = pikopiko::parse_with("A o4 'c e+ > g'4.", &Dialect::PIKOPIKO);
    assert!(d.is_empty(), "{d:?}");
    let Node::Chord { notes, len, .. } = &ast.tracks[0].nodes[1] else {
        panic!("{:?}", ast.tracks[0].nodes);
    };
    let got: Vec<(char, i8, i8)> = notes
        .iter()
        .map(|n| (n.pitch.letter, n.pitch.accidental, n.octave))
        .collect();
    assert_eq!(got, [('c', 0, 0), ('e', 1, 0), ('g', 0, 1)]);
    assert_eq!((len.value, len.dots), (Some(4), 1));
    // 空白は任意
    let (ast2, d) = pikopiko::parse_with("A 'ceg'", &Dialect::PIKOPIKO);
    assert!(d.is_empty(), "{d:?}");
    assert!(matches!(&ast2.tracks[0].nodes[0], Node::Chord { notes, .. } if notes.len() == 3));
}

#[test]
fn 和音の音は同じtickで鳴り後ろの音長が全体の長さ() {
    let s = poly("o4 l8 'c e g'4 d");
    assert_eq!(
        sounds(&s),
        [(0, vec![60, 64, 67], false), (480 * S, vec![62], false)]
    );
    // 和音から単音へは離してから鳴らす
    assert_eq!(offs(&s), [480 * S, 720 * S]);
    assert_eq!(s.length_ticks, 720 * S);
}

#[test]
fn 和音の中のオクターブは後に残さない() {
    // 2 つ目の和音も最後の e も o4 から
    let s = poly("o4 'c e g > c'2 'd f a > d'2 e4");
    assert_eq!(
        sounds(&s),
        [
            (0, vec![60, 64, 67, 72], false),
            (960 * S, vec![62, 65, 69, 74], false),
            (1920 * S, vec![64], false)
        ]
    );
    // 先頭の `<` も中だけ
    let s = poly("o4 '<a > c e'4 c");
    assert_eq!(sounds(&s)[0].1, [57, 60, 64]);
    assert_eq!(sounds(&s)[1].1, [60]);
}

#[test]
fn 隙間なく続く和音も鳴らし直す() {
    // 単音と同じく、隙間がなくても前の音を離してから新しい音として鳴らす（音源はエンベロープを頭から鳴らす）
    let s = poly("o4 c4 'c e'4 'd f'4 r4 'e g'4");
    let v: Vec<bool> = sounds(&s).iter().map(|x| x.2).collect();
    assert_eq!(v, [false, false, false, false]);
    assert_eq!(offs(&s), [480 * S, 960 * S, 1440 * S, 2400 * S]);
}

#[test]
fn andで和音をつなぐ() {
    // `&` の次の和音は、前の音（単音か和音）を離さずに音源へ渡す（legato）。つないだ所には NoteOff を置かない
    let s = poly("o4 c4 & 'c e'4 & 'd f'4 r4 'e g'4");
    let v: Vec<bool> = sounds(&s).iter().map(|x| x.2).collect();
    assert_eq!(v, [false, true, true, false]);
    assert_eq!(offs(&s), [1440 * S, 2400 * S]);
    // 前の音を早めに離す長さ（q7）でも、`&` ならつなぐ
    let s = poly("o4 q7 'c e'4 & 'd f'4");
    assert!(sounds(&s)[1].2);
}

#[test]
fn 和音は伸ばせて和音どうしならつなげる() {
    let s = poly("o4 'c e'4^8 d");
    assert_eq!(sounds(&s)[1].0, 720 * S);
    // 和音の後の `&` の次は和音だけ（単音は E0210。和音を伸ばすのは `^`）
    assert_eq!(codes("#synth poly\nA 'c e'4 & d"), ["E0210"]);
    assert_eq!(codes("#synth poly\nA 'c e'4 & r"), ["E0210"]);
    assert!(codes("#synth poly\nA c & 'c e'4").is_empty());
    assert!(codes("#synth poly\nA 'c e'4 & 'c e'").is_empty());
    // `&` の後の単音へは、続けて `&` で単音をつなげる（和音の後の印が残らない）
    assert!(codes("#synth poly\nA 'c e'4 & 'c e'4 c4 & d4").is_empty());
}

#[test]
fn 和音の書き方の誤り() {
    // 1 音だけ（修正候補は音符）
    let (_, d) = pikopiko::compile_with_diagnostics("A 'c+'4");
    assert_eq!(d[0].code, "E0226");
    assert_eq!(d[0].suggestion.as_deref(), Some("c+"));
    assert_eq!(codes("#synth poly\nA ''4"), ["E0226"]);
    // 中に音長・o・{ } など
    assert_eq!(codes("#synth poly\nA 'c4 e'4"), ["E0226"]);
    assert_eq!(codes("#synth poly\nA 'c o5 e'4"), ["E0226"]);
    assert_eq!(codes("#synth poly\nA 'c {e g}'4"), ["E0226"]);
    // 閉じていない（行の残りは読み飛ばす）
    assert_eq!(codes("#synth poly\nA 'c e g 4 r4\nA d"), ["E0226"]);
    // 9 音
    assert_eq!(codes("#synth poly\nA 'c d e f g a b > c d'4"), ["E0226"]);
}

#[test]
fn バッククォートは単引用符を案内する() {
    let synths = synths();
    let opts = CompileOptions {
        synths: &synths,
        ..CompileOptions::default()
    };
    let (song, d) = compile_with("#synth poly\nA `ceg`4", &opts);
    assert!(song.is_none());
    let c: Vec<_> = d
        .iter()
        .map(|d| (d.code, d.suggestion.as_deref()))
        .collect();
    assert_eq!(c, [("E0227", Some("'")), ("E0227", Some("'"))]);
    // classic 方言でも同じ
    let (_, d) = compile_with("#dialect classic\n#synth poly\nA `ceg`4", &opts);
    assert_eq!(d[0].code, "E0227");
    // classic 方言でも単引用符で書ける
    let (song, d) = compile_with("#dialect classic\n#synth poly\nA 'C E G'4", &opts);
    assert!(d.is_empty(), "{d:?}");
    assert_eq!(sounds(&song.unwrap())[0].1, [60, 64, 67]);
}

#[test]
fn 同時発音数を超える和音は誤り() {
    // 内蔵音源はすべて単音
    assert_eq!(codes("A 'c e'4"), ["E0506"]);
    assert_eq!(codes("#synth ay\nA 'c e'4"), ["E0506"]);
    assert_eq!(codes("#synth poly\nA 'c e g b > d'4"), ["E0506"]);
    assert!(codes("#synth poly\nA 'c e g b'4").is_empty());
}

#[test]
fn 和音の音域の誤り() {
    assert_eq!(codes("#synth poly\nA o9 'c > c'4"), ["E0305"]);
    assert_eq!(codes("#synth poly\nA o9 'c g+'4"), ["E0304"]);
}

/// 和音を鳴らしたときの音源への呼び出し。
fn calls(spec: &'static SynthSpec, src: &str) -> Vec<Call> {
    let synths = synths();
    let opts = CompileOptions {
        synths: &synths,
        ..CompileOptions::default()
    };
    let (song, d) = compile_with(&format!("#synth {}\nA {src}", spec.name), &opts);
    assert!(d.is_empty(), "{d:?}");
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    LOG.lock().unwrap().clear();
    let mut p = Player::with_spec(Arc::new(song.unwrap()), 1_000, spec);
    let mut buf = vec![[0.0f32; 2]; 4_000];
    p.render(&mut buf);
    let out = LOG.lock().unwrap().clone();
    out
}

/// LOG を使うテストを 1 つずつ動かす。
static SERIAL: Mutex<()> = Mutex::new(());

#[test]
fn プレイヤーは和音をchord_onで渡す() {
    // `&` でつないだ和音は legato、隙間なく続くだけの和音は離してから鳴らす
    let c = calls(&POLY, "t120 o4 c4 & 'c e'4 & 'd f'4 r4 'e g'4 'f a'4");
    assert_eq!(
        c,
        [
            Call::On(60),
            Call::Chord(vec![60, 64], true),
            Call::Chord(vec![62, 65], true),
            Call::Off,
            Call::Chord(vec![64, 67], false),
            Call::Off,
            Call::Chord(vec![65, 69], false),
            Call::Off,
            // 曲の終わりで全チャンネルを止める
            Call::Off,
        ]
    );
}

#[test]
fn 既定のchord_onは単音の鳴らし直しと同じ() {
    let c = calls(&MONO_DEFAULT, "t120 o4 c4 'c e'4 r4 'e g'4");
    assert_eq!(
        c,
        [
            Call::On(60),
            Call::Off,
            Call::On(60),
            Call::Off,
            Call::On(64),
            Call::Off,
            Call::Off,
        ]
    );
    // トレイトの既定の実装も同じ
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    LOG.lock().unwrap().clear();
    let mut p = Plain;
    p.chord_on(0, &[60, 64], 15, true);
    p.chord_on(0, &[62, 65], 15, false);
    assert_eq!(
        *LOG.lock().unwrap(),
        [Call::Off, Call::On(60), Call::On(62)]
    );
}

#[test]
fn 和音はバイナリにできない() {
    let s = poly("'c e'4");
    assert_eq!(
        pikopiko::export::binary::encode(&s),
        Err(pikopiko::export::binary::EncodeError::Chord)
    );
}

#[test]
fn 曲の概要は和音を1音と数え全部の音を音域に入れる() {
    let info = pikopiko::describe(&poly("o4 'c e g > c'4 d"));
    let t = &info.tracks[0];
    assert_eq!(t.note_count, 2);
    assert_eq!((t.lowest_key, t.highest_key), (Some(60), Some(72)));
}

#[test]
fn 和音を移調する() {
    let synths = synths();
    let opts = CompileOptions {
        synths: &synths,
        ..CompileOptions::default()
    };
    let src = "#synth poly\nA o4 'c e g'4 'a > c e'8. d";
    let n = src.chars().count();
    let t = transpose(src, 0..n, 3, &opts).unwrap();
    assert_eq!(t.text, "#synth poly\nA o4 'd+ g a+'4 '>c d+ g'8. f");
    assert_eq!(t.notes, 7);
    let before = poly("o4 'c e g'4 'a > c e'8. d");
    let after = compile_with(&t.text, &opts).0.unwrap();
    let shift = |s: &Song| -> Vec<Vec<u8>> { sounds(s).into_iter().map(|x| x.1).collect() };
    let want: Vec<Vec<u8>> = shift(&before)
        .into_iter()
        .map(|v| v.into_iter().map(|k| k + 3).collect())
        .collect();
    assert_eq!(shift(&after), want);
    // 下へ（和音の後のオクターブは変わらない）
    let t = transpose(src, 0..n, -1, &opts).unwrap();
    assert_eq!(t.text, "#synth poly\nA o4 '<b >d+ f+'4 'g+ b >d+'8. c+");
}
