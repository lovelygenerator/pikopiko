//! `#sample スロット "パス" [元の高さ]`：曲に書いて録音（WAV）を読み込み、`va` のサンプラー（`@14`）で鳴らす。
#![cfg(feature = "va")]

use pikopiko::compiler::include::Files;
use pikopiko::CompileOptions;
use std::path::PathBuf;

const SR: u32 = 48_000;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pikopiko-sample-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write_sine(d: &std::path::Path, file: &str) {
    let pcm: Vec<[f32; 2]> = (0..SR as usize / 2)
        .map(|i| {
            let v = 0.8 * (i as f32 * std::f32::consts::TAU / 100.0).sin();
            [v, v]
        })
        .collect();
    std::fs::write(d.join(file), pikopiko::export::wav::encode_pcm16(&pcm, SR)).unwrap();
}

fn compile(src: &str, files: Option<&Files>) -> (Option<pikopiko::Song>, Vec<String>) {
    let opts = CompileOptions::default()
        .with_synths(pikopiko::synth::ALL)
        .with_include(files.map(|f| f as &dyn pikopiko::compiler::include::Include));
    let (song, diags) = pikopiko::compile_with(src, &opts);
    (song, diags.iter().map(|d| d.code.to_string()).collect())
}

fn rms(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    (pcm[a..b].iter().map(|f| f[0] * f[0]).sum::<f32>() / (b - a) as f32).sqrt()
}

#[test]
fn a_sample_in_the_song_is_played_by_the_sampler() {
    let d = dir("ok");
    write_sine(&d, "tone.wav");
    let files = Files::new(&d);
    let src = "#synth va\n#sample 2 \"tone.wav\" 60\nA t120 @14 %smp=2 o4 c4";
    let (song, codes) = compile(src, Some(&files));
    assert!(codes.is_empty(), "{codes:?}");
    let song = song.unwrap();
    assert_eq!(song.primary_synth().samples.len(), 1);
    assert_eq!(song.primary_synth().samples[0].slot, 2);
    assert_eq!(song.primary_synth().samples[0].root_key, Some(60));
    // 登録済みの音源が、そのまま鳴らす（Player が作る音源にも録音が入る）
    let pcm = pikopiko::render_to_vec(&song, SR);
    assert!(rms(&pcm, 0.05, 0.4) > 0.05);
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn the_path_is_relative_to_the_song() {
    let d = dir("rel");
    std::fs::create_dir_all(d.join("sub")).unwrap();
    write_sine(&d.join("sub"), "tone.wav");
    let files = Files::new(&d);
    let (_, codes) = compile(
        "#synth va\n#sample 0 \"sub/tone.wav\"\nA @14 o4 c4",
        Some(&files),
    );
    assert!(codes.is_empty(), "{codes:?}");
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn errors_are_reported() {
    let d = dir("err");
    write_sine(&d, "tone.wav");
    let files = Files::new(&d);
    // 読めない
    let (_, c) = compile("#synth va\n#sample 0 \"none.wav\"\nA @14 c4", Some(&files));
    assert_eq!(c, ["E0601"]);
    // 読み込みの口がない
    let (_, c) = compile("#synth va\n#sample 0 \"tone.wav\"\nA @14 c4", None);
    assert_eq!(c, ["E0601"]);
    // スロットの範囲の外・書き方の誤り
    let (_, c) = compile("#synth va\n#sample 8 \"tone.wav\"\nA @14 c4", Some(&files));
    assert_eq!(c, ["E0228"]);
    let (_, c) = compile("#synth va\n#sample 0 tone.wav\nA @14 c4", Some(&files));
    assert_eq!(c, ["E0228"]);
    let (_, c) = compile(
        "#synth va\n#sample 0 \"tone.wav\" 200\nA @14 c4",
        Some(&files),
    );
    assert_eq!(c, ["E0228"]);
    // トラック行のあと
    let (_, c) = compile("#synth va\nA @14 c4\n#sample 0 \"tone.wav\"", Some(&files));
    assert_eq!(c, ["E0217"]);
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn the_later_sample_wins_for_the_same_slot() {
    let d = dir("dup");
    write_sine(&d, "a.wav");
    write_sine(&d, "b.wav");
    let files = Files::new(&d);
    let (song, codes) = compile(
        "#synth va\n#sample 1 \"a.wav\"\n#sample 1 \"b.wav\" 48\nA @14 %smp=1 c4",
        Some(&files),
    );
    assert!(codes.is_empty(), "{codes:?}");
    let song = song.unwrap();
    assert_eq!(song.primary_synth().samples.len(), 1);
    assert_eq!(song.primary_synth().samples[0].path, "b.wav");
    assert_eq!(song.primary_synth().samples[0].root_key, Some(48));
    std::fs::remove_dir_all(&d).ok();
}

/// 読めない録音は E0604（`#sample` の行の位置）。読める録音は何も出さない。
#[test]
fn unreadable_wav_is_reported() {
    let d = dir("bad");
    write_sine(&d, "ok.wav");
    std::fs::write(d.join("bad.wav"), b"not a wav at all").unwrap();
    let files = Files::new(&d);
    let (_, codes) = compile(
        "#synth va\n#sample 0 \"ok.wav\" 60\n1: @14 c\n",
        Some(&files),
    );
    assert!(!codes.contains(&"E0604".to_string()), "{codes:?}");
    let (_, codes) = compile(
        "#synth va\n#sample 0 \"bad.wav\" 60\n1: @14 c\n",
        Some(&files),
    );
    assert!(codes.contains(&"E0604".to_string()), "{codes:?}");
}
