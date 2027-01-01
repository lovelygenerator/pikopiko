//! 音色のエンベロープ（`@duty`）。解析・展開と、`Player` が段ごとに音色（`set_tone`）を動かすことを確かめる。

use std::sync::{Arc, Mutex};

use pikopiko::export::binary::encode;
use pikopiko::{compile, compile_with_diagnostics, EventKind, Player, Synth};

fn codes(src: &str) -> Vec<&'static str> {
    let (_, d) = compile_with_diagnostics(src);
    d.iter().map(|d| d.code).collect()
}

#[test]
fn duty_is_defined_like_an_envelope_and_selected() {
    let song = compile("@duty d = 0:2 * 1:2 2:2 / 3\nA @duty d c4 @duty off d4").unwrap();
    assert_eq!(song.duties.len(), 1);
    let d = &song.duties[0];
    assert_eq!(d.name, "d");
    let pack = pikopiko::runtime::envelope::pack_step;
    assert_eq!(d.steps, [pack(0, 2), pack(1, 2), pack(2, 2), pack(3, 1)]);
    assert_eq!((d.loop_at, d.release_at), (Some(1), Some(3)));
    let sel: Vec<_> = song
        .events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Duty(v) => Some(v),
            _ => None,
        })
        .collect();
    assert_eq!(sel, [Some(0), None]);
}

fn keys(src: &str) -> Vec<(&'static str, &'static str)> {
    let (_, d) = compile_with_diagnostics(src);
    d.iter().map(|d| (d.code, d.key)).collect()
}

#[test]
fn diagnostics() {
    // 値が 15 を超える／読めない／未定義／重複
    assert_eq!(codes("@duty d = 16\nA @duty d c"), vec!["E0301"]);
    assert_eq!(codes("@duty d = x\nA @duty d c"), vec!["E0223"]);
    assert_eq!(codes("A @duty nothing c").len(), 1);
    assert!(!codes("@duty d = 0\n@duty d = 1\nA @duty d c").is_empty());
}

/// `@duty` の定義の誤りは `@env` の文（E0220・E0221）ではなく、ほかのエフェクトの定義と同じ
/// E0223・E0224 で、`@duty` の名前を出す。
#[test]
fn definition_errors_name_duty() {
    assert_eq!(keys("@duty x 1 2\nA c"), [("E0223", "E0223-at-line-start")]);
    let (_, d) = compile_with_diagnostics("@duty x 1 2\nA c");
    assert_eq!(d[0].suggestion.as_deref(), Some("A @duty x 1 2"));
    assert_eq!(keys("@duty = 1 2\nA c"), [("E0223", "E0223-name-missing")]);
    assert_eq!(keys("@duty off = 1 2\nA c"), [("E0224", "E0224-reserved")]);
    assert_eq!(
        keys("@duty d = 16\nA @duty d c"),
        [("E0301", "E0301-duty-value")]
    );
    assert_eq!(
        keys("@duty d = 1 * 2 * 3\nA @duty d c"),
        [("E0223", "E0223-loop-twice")]
    );
    assert_eq!(
        keys("@duty d = 1 / 2 / 3\nA @duty d c"),
        [("E0223", "E0223-release-twice")]
    );
    // 重複はエフェクトと同じ E0410（`@env` の E0408 ではない）
    assert_eq!(
        keys("@duty d = 0\n@duty d = 1\nA @duty d c"),
        [("E0410", "E0410-duplicate")]
    );
    // 英語の文にも `@duty` が出る
    let (_, d) = compile_with_diagnostics("@duty x 1 2\nA c");
    assert!(d[0].message_in("en").contains("@duty"));
    assert!(d[0].message_in("ja").contains("@duty"));
}

/// `@env` の名前がないときは `~` ではなく `@env` の文。
#[test]
fn env_without_a_name_names_env() {
    assert_eq!(
        keys("@env = 15 9\nA c"),
        [("E0220", "E0220-env-name-missing")]
    );
}

/// `set_tone` と `note_on` の呼び出しを記録する音源。
#[derive(Default)]
struct Log(Arc<Mutex<Vec<(&'static str, i32)>>>);

impl Synth for Log {
    fn channels(&self) -> usize {
        2
    }
    fn reset(&mut self) {}
    fn set_tone(&mut self, _: usize, t: u8) {
        self.0.lock().unwrap().push(("tone", t as i32));
    }
    fn set_param(&mut self, _: usize, _: u8, _: u32) {}
    fn note_on(&mut self, _: usize, key: u8, _: u8) {
        self.0.lock().unwrap().push(("on", key as i32));
    }
    fn note_off(&mut self, _: usize) {}
    fn set_volume(&mut self, _: usize, _: u8) {}
    fn set_pitch(&mut self, _: usize, _: i32) {}
    fn next(&mut self, _: u32) -> [f32; 2] {
        [0.0; 2]
    }
}

/// 60 Hz（1 サンプル = 1 フレーム）で `frames` サンプル鳴らし、記録を順に返す。
fn run(src: &str, frames: usize) -> Vec<(&'static str, i32)> {
    let song = Arc::new(compile(src).unwrap());
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut p = Player::with_synth(song, 60, Box::new(Log(log.clone())));
    let mut out = vec![[0.0f32; 2]; frames];
    p.render(&mut out);
    let v = log.lock().unwrap().clone();
    v
}

#[test]
fn player_steps_the_tone_and_sets_it_before_the_note() {
    // 1 段 1 フレーム：音を鳴らす前に最初の段の音色にし、1 フレームごとに 1 → 2 → 1 …（* から繰り返す）
    let got = run("@duty d = 0 * 1 2\nA t60 @duty d c1", 5);
    assert_eq!(
        got,
        [
            ("tone", 0),
            ("on", 60),
            ("tone", 1),
            ("tone", 2),
            ("tone", 1),
            ("tone", 2),
            ("tone", 1),
        ]
    );
}

#[test]
fn off_returns_to_the_tone_written_last() {
    let got = run("@duty d = 5 6\nA t60 @1 @duty d c1 @duty off c1", 3);
    // 1 音目は 5 → 6（最後の段で止まる）。`off` で書いた音色 1 に戻る
    assert_eq!(got.first(), Some(&("tone", 1)));
    let tones: Vec<i32> = got
        .iter()
        .filter(|(k, _)| *k == "tone")
        .map(|(_, v)| *v)
        .collect();
    assert_eq!(&tones[..3], &[1, 5, 6]);
}

#[test]
fn restarts_from_the_first_step_on_each_new_note() {
    let got = run("@duty d = 0:1 3:100\nA t60 @duty d c8 r8 c8", 80);
    let tones: Vec<i32> = got
        .iter()
        .filter(|(k, _)| *k == "tone")
        .map(|(_, v)| *v)
        .collect();
    // どちらの音も 0 から始まる
    assert_eq!(tones.iter().filter(|&&t| t == 0).count(), 2);
}

#[test]
fn binary_supports_duty() {
    // バイナリの確認は `tests/integration/duty_binary.rs`（`Player` と同じ音になること）
    let song = compile("@duty d = 0 1\nA @duty d c4").unwrap();
    assert!(encode(&song).is_ok());
}

#[test]
fn songs_without_duty_are_unchanged() {
    let song = compile("A t120 c4 d4 e4").unwrap();
    assert!(song.duties.is_empty());
    assert!(encode(&song).is_ok());
}

#[test]
fn duty_on_a_synth_without_duty_tones_warns_once() {
    // AY は音色の番号が別の意味なので、曲で最初の 1 か所だけ W0114
    let (_, d) = compile_with_diagnostics("#synth ay\n@duty d = 0 1\nA @duty d c4 @duty d d4");
    let w: Vec<_> = d.iter().filter(|d| d.code == "W0114").collect();
    assert_eq!(w.len(), 1, "{d:?}");
    // 解除だけなら出ない。`basic`（音色の番号がパルス幅）でも出ない
    assert!(!codes("#synth ay\nA @duty off c4").contains(&"W0114"));
    assert!(!codes("@duty d = 0 1\nA @duty d c4").contains(&"W0114"));
}
