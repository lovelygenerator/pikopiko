//! アルペジオ（`@arp`、省略記法 `en` / `enof`）。
//! 解析・展開と、`Player` で音の高さが半音ずつ動くことを確かめる。
//! バイナリと `Player` の一致は `tests/integration/binary.rs`。

use std::sync::{Arc, Mutex};

use pikopiko::{compile, compile_with_diagnostics, EventKind, Player, Song, Span, Synth};

fn codes(src: &str) -> Vec<&'static str> {
    let (_, d) = compile_with_diagnostics(src);
    d.iter().map(|d| d.code).collect()
}

fn no_spans(src: &str) -> Song {
    let mut song = compile(src).unwrap();
    for e in &mut song.events {
        e.span = Span::new(0, 0, 0);
    }
    song
}

#[test]
fn arp_is_defined_in_semitones_and_selected() {
    let song = compile("@arp m = * 0:2 4:2 7:2 / -12:3\nA @arp m c4 @arp off d4").unwrap();
    assert_eq!(song.arps.len(), 1);
    let a = &song.arps[0];
    assert_eq!(a.name, "m");
    // 段の値はセント（半音 × 100）
    assert_eq!(a.steps, [(0, 2), (400, 2), (700, 2), (-1200, 3)]);
    assert_eq!((a.loop_at, a.release_at), (Some(0), Some(3)));
    let sel: Vec<_> = song
        .events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Arp(v) => Some(v),
            _ => None,
        })
        .collect();
    assert_eq!(sel, [Some(0), None]);
}

#[test]
fn shorthand_gives_the_same_song_as_the_at_form() {
    let long = no_spans("@arp m = * 0 4 7\nA @arp m c4 @arp off d4 e4");
    let short = no_spans("@arp m = * 0 4 7\nA en m c4 enof d4 e4");
    assert_eq!(long, short);
    // 音符の e の後ろに n が続くときだけ省略記法（`cen m` は `c` と `en m`）
    let glued = no_spans("@arp m = * 0 4 7\nA cen m d");
    let spaced = no_spans("@arp m = * 0 4 7\nA c en m d");
    assert_eq!(glued, spaced);
}

#[test]
fn diagnostics_use_the_effect_codes() {
    assert_eq!(codes("@arp m = 0 49\nA @arp m c"), vec!["E0301"]);
    assert_eq!(codes("@arp m = 0 -48 48\nA @arp m c"), Vec::<&str>::new());
    assert_eq!(codes("@arp m = 0 x\nA @arp m c"), vec!["E0223"]);
    assert_eq!(codes("@arp off = 0 4\nA c"), vec!["E0224"]);
    assert_eq!(codes("A @arp nothing c"), vec!["E0409"]);
    assert_eq!(codes("@arp m = 0\n@arp m = 4\nA @arp m c"), vec!["E0410"]);
    assert_eq!(codes("@arp m = 0 4\nA c"), vec!["W0105"]);
    assert_eq!(codes("A en"), vec!["E0223"]);
    assert_eq!(codes("A @arp"), vec!["E0223"]);
    // 音の高さのない音色（AY のノイズのみ）では効かない
    assert_eq!(
        codes("#synth ay\n@arp m = 0 4\nA @1 @arp m c"),
        vec!["W0106"]
    );
}

#[test]
fn undefined_arp_suggests_the_definition() {
    let (_, d) = compile_with_diagnostics("@arp maj = * 0 4 7\nA @arp mag c");
    let e = d.iter().find(|d| d.code == "E0409").unwrap();
    assert_eq!(e.suggestion.as_deref(), Some("@arp maj"));
    assert!(
        e.message().contains("@arp mag = * 0 4 7"),
        "{}",
        e.message()
    );
}

/// `set_pitch` と `note_on` の呼び出しを記録する音源。
#[derive(Default)]
struct Log(Arc<Mutex<Vec<(&'static str, i32)>>>);

impl Synth for Log {
    fn channels(&self) -> usize {
        2
    }
    fn reset(&mut self) {}
    fn set_tone(&mut self, _: usize, _: u8) {}
    fn set_param(&mut self, _: usize, _: u8, _: u32) {}
    fn note_on(&mut self, _: usize, key: u8, _: u8) {
        self.0.lock().unwrap().push(("on", key as i32));
    }
    fn note_off(&mut self, _: usize) {}
    fn set_volume(&mut self, _: usize, _: u8) {}
    fn set_pitch(&mut self, _: usize, cents_q8: i32) {
        self.0.lock().unwrap().push(("pitch", cents_q8));
    }
    fn next(&mut self, _: u32) -> [f32; 2] {
        [0.0; 2]
    }
}

/// 60 Hz（1 サンプル = 1 フレーム）で `frames` サンプル鳴らし、`note_on` の鍵と `set_pitch` の値（セント）を順に返す。
fn pitches(src: &str, frames: usize) -> Vec<(&'static str, i32)> {
    let song = Arc::new(compile(src).unwrap());
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut p = Player::with_synth(song, 60, Box::new(Log(log.clone())));
    let mut out = vec![[0.0f32; 2]; frames];
    p.render(&mut out);
    let v = log.lock().unwrap().clone();
    v.into_iter()
        .map(|(k, v)| if k == "pitch" { (k, v / 256) } else { (k, v) })
        .collect()
}

#[test]
fn player_steps_the_pitch_by_semitones() {
    // 1 段 1 フレーム（60 Hz で 1 サンプル）：0（鳴らした時点）→ +4 → +7 → 0 …
    let got = pitches("@arp m = * 0 4 7\nA t60 @arp m c1", 6);
    assert_eq!(
        got,
        [
            ("on", 60),
            ("pitch", 400),
            ("pitch", 700),
            ("pitch", 0),
            ("pitch", 400),
            ("pitch", 700),
            ("pitch", 0),
        ]
    );
}

#[test]
fn arp_adds_to_detune_and_restarts_on_new_notes_only() {
    // デチューン -20 セントに足し合わさる
    let got = pitches(
        "@arp m = * 0 12\n@detune d = -20\nA t60 @detune d @arp m c1",
        3,
    );
    assert_eq!(
        got,
        [
            ("pitch", -20),
            ("on", 60),
            ("pitch", 1180),
            ("pitch", -20),
            ("pitch", 1180)
        ]
    );
    // `&` でつないだ音では始め直さない（段が続く）。新しい音では頭（0）から。
    // t60 の全音符は 240 フレーム。段は 100 フレームずつで、繰り返さずに最後の段で止まる
    let got = pitches("@arp m = 0:100 4:100 7:100\nA t60 @arp m c1&d1 e1", 600);
    assert_eq!(
        got,
        [
            ("on", 60),
            ("pitch", 400),
            ("pitch", 700),
            ("on", 62),
            ("pitch", 0),
            ("on", 64),
            ("pitch", 400)
        ]
    );
}

#[test]
fn chord_gets_the_same_arp() {
    // 和音は書ける音源が要るので、和音のある曲の展開だけを見る（音は tests/integration/chord.rs の音源で）
    let (_, d) = compile_with_diagnostics("@arp m = * 0 12\nA @arp m 'c e g'4");
    // 内蔵音源は単音なので E0506 だけ（@arp は和音でも書ける）
    assert_eq!(d.iter().map(|d| d.code).collect::<Vec<_>>(), ["E0506"]);
}
