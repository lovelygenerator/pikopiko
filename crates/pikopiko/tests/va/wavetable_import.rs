//! `#wavetable スロット "パス"`：1 周期の波形を並べた WAV を取り込み、`va` のウェーブテーブル
//! （`@13 %wt=9 %wt_slot=n`）で鳴らす。
#![cfg(feature = "va")]

use pikopiko::compiler::include::Files;
use pikopiko::CompileOptions;
use std::path::{Path, PathBuf};

const SR: u32 = 48_000;
const N: usize = 2048;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pikopiko-wt-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// 列 f が「f+1 次までの倍音ののこぎり波」の表（列が進むほど明るい）を書く。
fn write_table(d: &Path, file: &str, frames: usize) {
    let mut pcm = Vec::new();
    for f in 0..frames {
        for i in 0..N {
            let t = i as f32 / N as f32;
            let v: f32 = (1..=f * 8 + 1)
                .map(|h| (std::f32::consts::TAU * h as f32 * t).sin() / h as f32)
                .sum::<f32>()
                * 0.4;
            pcm.push([v, v]);
        }
    }
    std::fs::write(
        d.join(file),
        pikopiko::export::wav::encode_pcm16(&pcm, 44_100),
    )
    .unwrap();
}

fn compile(src: &str, files: Option<&Files>) -> (Option<pikopiko::Song>, Vec<String>) {
    let opts = CompileOptions {
        synths: pikopiko::synth::ALL,
        include: files.map(|f| f as &dyn pikopiko::compiler::include::Include),
        ..Default::default()
    };
    let (song, diags) = pikopiko::compile_with(src, &opts);
    (song, diags.iter().map(|d| d.code.to_string()).collect())
}

fn rms(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    (pcm[a..b].iter().map(|f| f[0] * f[0]).sum::<f32>() / (b - a) as f32).sqrt()
}

/// 隣り合うサンプルの差の平均を音量で割った値（高い倍音の割合の目安）。
fn brightness(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let s = &pcm[a..b];
    let diff: f32 = s.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).sum();
    let level: f32 = s.iter().map(|f| f[0].abs()).sum::<f32>() + 1e-9;
    diff / level
}

#[test]
fn an_imported_table_plays_and_wt_pos_moves_through_its_frames() {
    let d = dir("ok");
    write_table(&d, "t.wav", 16);
    let files = Files::new(&d);
    let src = |pos: u32| {
        format!(
            "#synth va\n#wavetable 3 \"t.wav\"\nA t120 @13 %wt=9 %wt_slot=3 %wt_pos={pos} %voices=1 %cutoff=127 o3 a2"
        )
    };
    let (song, codes) = compile(&src(0), Some(&files));
    assert!(codes.is_empty(), "{codes:?}");
    let song = song.unwrap();
    assert_eq!(song.synth.wavetables.len(), 1);
    let dark = pikopiko::synth::render(&song, SR, 0);
    assert!(rms(&dark, 0.1, 0.8) > 0.02);
    let (bright, _) = compile(&src(100), Some(&files));
    let bright = pikopiko::synth::render(&bright.unwrap(), SR, 0);
    assert!(
        brightness(&bright, 0.1, 0.8) > brightness(&dark, 0.1, 0.8) * 1.5,
        "{} / {}",
        brightness(&bright, 0.1, 0.8),
        brightness(&dark, 0.1, 0.8)
    );
    std::fs::remove_dir_all(&d).ok();
}

/// 空のスロットは鳴らない。取り込みを使わない曲は今までと同じ音。
#[test]
fn empty_slot_is_silent_and_other_songs_are_unchanged() {
    let (song, _) = compile(
        "#synth va\nA t120 @13 %wt=9 %wt_slot=5 %voices=1 o4 c2",
        None,
    );
    let pcm = pikopiko::synth::render(&song.unwrap(), SR, 0);
    assert!(rms(&pcm, 0.0, 1.0) < 1e-6);
    let d = dir("same");
    write_table(&d, "t.wav", 2);
    let files = Files::new(&d);
    let plain = "A t120 @13 %wt=3 %wt_pos=40 %voices=5 o4 c e g";
    let (a, _) = compile(&format!("#synth va\n{plain}"), None);
    let (b, codes) = compile(
        &format!("#synth va\n#wavetable 0 \"t.wav\"\n{plain}"),
        Some(&files),
    );
    assert!(codes.is_empty(), "{codes:?}");
    assert_eq!(
        pikopiko::synth::render(&a.unwrap(), SR, 0),
        pikopiko::synth::render(&b.unwrap(), SR, 0)
    );
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn diagnostics() {
    let d = dir("diag");
    write_table(&d, "t.wav", 2);
    std::fs::write(d.join("bad.wav"), b"not a wav").unwrap();
    let files = Files::new(&d);
    let codes = |src: &str| compile(src, Some(&files)).1;
    // 書き方・スロット・キー・位置
    assert!(codes("#synth va\n#wavetable \"t.wav\"\nA c").contains(&"E0228".to_string()));
    assert!(codes("#synth va\n#wavetable 8 \"t.wav\"\nA c").contains(&"E0228".to_string()));
    assert!(codes("#synth va\n#wavetable 0 \"t.wav\" morph=9\nA c").contains(&"E0228".to_string()));
    assert!(codes("#synth va\n#wavetable 0 \"t.wav\" morph=3\nA c").contains(&"E0228".to_string()));
    for m in [1, 2, 4, 8] {
        assert_eq!(
            codes(&format!(
                "#synth va\n#wavetable 0 \"t.wav\" morph={m}\nA @13 %wt=9 c"
            )),
            Vec::<String>::new()
        );
    }
    assert!(codes("#synth va\nA c\n#wavetable 0 \"t.wav\"").contains(&"E0217".to_string()));
    // 読めない・表にできない
    assert!(codes("#synth va\n#wavetable 0 \"none.wav\"\nA c").contains(&"E0601".to_string()));
    assert!(codes("#synth va\n#wavetable 0 \"bad.wav\"\nA c").contains(&"E0605".to_string()));
    assert!(codes("#synth va\n#wavetable 0 \"t.wav\" frame=8\nA c").contains(&"E0605".to_string()));
    // 読み込む口がない環境
    assert!(compile("#synth va\n#wavetable 0 \"t.wav\"\nA c", None)
        .1
        .contains(&"E0601".to_string()));
    std::fs::remove_dir_all(&d).ok();
}

/// `frame=` で 1 周期の点の数を変えられる（256 点 × 8 列の表）。
#[test]
fn frame_option_splits_the_file() {
    let d = dir("frame");
    let mut pcm = Vec::new();
    for i in 0..256 * 8 {
        let v = (std::f32::consts::TAU * (i % 256) as f32 / 256.0).sin() * 0.5;
        pcm.push([v, v]);
    }
    std::fs::write(
        d.join("s.wav"),
        pikopiko::export::wav::encode_pcm16(&pcm, 44_100),
    )
    .unwrap();
    let files = Files::new(&d);
    let (song, codes) = compile(
        "#synth va\n#wavetable 0 \"s.wav\" frame=256\nA t120 @13 %wt=9 %voices=1 o4 a2",
        Some(&files),
    );
    assert!(codes.is_empty(), "{codes:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), SR, 0);
    // サイン波の 1 周期なので、ほぼ倍音がない（暗い）
    assert!(rms(&pcm, 0.1, 0.8) > 0.02);
    assert!(
        brightness(&pcm, 0.1, 0.8) < 0.2,
        "{}",
        brightness(&pcm, 0.1, 0.8)
    );
    std::fs::remove_dir_all(&d).ok();
}

/// `morph=`：位相が逆の 2 列の真ん中（`wt_pos=50`）で、波形をそのまま混ぜると音が消えるが、
/// スペクトルのモーフでは両端と同じくらいの大きさで鳴る。
#[test]
fn morph_keeps_the_middle_loud() {
    let d = dir("morph");
    let mut pcm = Vec::new();
    for sign in [1.0f32, -1.0] {
        for i in 0..N {
            let x = std::f32::consts::TAU * i as f32 / N as f32;
            let v = sign * (0.5 * x.sin() + 0.2 * (3.0 * x).sin());
            pcm.push([v, v]);
        }
    }
    std::fs::write(
        d.join("t.wav"),
        pikopiko::export::wav::encode_pcm16(&pcm, 44_100),
    )
    .unwrap();
    let files = Files::new(&d);
    let play = |morph: u32, pos: u32| {
        let src = format!(
            "#synth va\n#wavetable 0 \"t.wav\" morph={morph} norm=0\n\
             A t120 @13 %wt=9 %wt_slot=0 %voices=1 %cutoff=127 %wt_pos={pos} o4 a2"
        );
        let (song, codes) = compile(&src, Some(&files));
        assert!(codes.is_empty(), "{codes:?}");
        rms(&pikopiko::synth::render(&song.unwrap(), SR, 0), 0.1, 0.8)
    };
    let (end, plain_mid, morph_mid) = (play(4, 0), play(1, 50), play(4, 50));
    std::fs::remove_dir_all(&d).ok();
    assert!(
        plain_mid < end * 0.05,
        "直線の真ん中 {plain_mid} / 端 {end}"
    );
    assert!(
        morph_mid > end * 0.9,
        "モーフの真ん中 {morph_mid} / 端 {end}"
    );
}

/// `extract=N`：録音（音の高さが動く、倍音の比が変わる音）から N 列を取り出して鳴らす。無音の録音や
/// 範囲の外の N は診断。
#[test]
fn extract_takes_cycles_from_a_recording() {
    let d = dir("extract");
    let rate = 44_100.0f32;
    let n = rate as usize;
    let mut ph = 0.0f32;
    let pcm: Vec<[f32; 2]> = (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            ph += 180.0 * (1.0 + t) / rate;
            let x = std::f32::consts::TAU * ph;
            // 前半は丸く、後半ほど 3 倍音が強い
            let v = 0.4 * (x.sin() + (0.1 + 0.6 * t) * (3.0 * x + 1.0).sin());
            [v, v]
        })
        .collect();
    std::fs::write(
        d.join("v.wav"),
        pikopiko::export::wav::encode_pcm16(&pcm, 44_100),
    )
    .unwrap();
    std::fs::write(
        d.join("silent.wav"),
        pikopiko::export::wav::encode_pcm16(&vec![[0.0f32; 2]; 4410], 44_100),
    )
    .unwrap();
    let files = Files::new(&d);
    let play = |pos: u32| {
        let src = format!(
            "#synth va\n#wavetable 0 \"v.wav\" extract=16\n\
             A t120 @13 %wt=9 %wt_slot=0 %voices=1 %cutoff=127 %wt_pos={pos} o4 a2"
        );
        let (song, codes) = compile(&src, Some(&files));
        assert!(codes.is_empty(), "{codes:?}");
        pikopiko::synth::render(&song.unwrap(), SR, 0)
    };
    let (first, last) = (play(0), play(100));
    assert!(rms(&first, 0.1, 0.8) > 0.05);
    // 後ろの列ほど 3 倍音が強いので明るい
    assert!(
        brightness(&last, 0.1, 0.8) > brightness(&first, 0.1, 0.8) * 1.3,
        "{} / {}",
        brightness(&last, 0.1, 0.8),
        brightness(&first, 0.1, 0.8)
    );
    let codes = |src: &str| compile(src, Some(&files)).1;
    assert_eq!(
        codes("#synth va\n#wavetable 0 \"silent.wav\" extract=4\nA c"),
        ["E0605"]
    );
    for bad in ["extract=1", "extract=257", "extract=x"] {
        assert!(
            codes(&format!("#synth va\n#wavetable 0 \"v.wav\" {bad}\nA c"))
                .contains(&"E0228".to_string())
        );
    }
    std::fs::remove_dir_all(&d).ok();
}
