//! `va` のハーモナイザー：`harm`・`harm_mode`・`harm_int`・`harm_int2`・`harm_key`・`harm_scale`。
//! 既定では音を変えないこと、重ねた声が狙った高さに出ること（半音の固定・スケール追従・2 声目）、
//! 元の音が残ること（センド型）、重ねても割れないことを確かめる。
//!
//! 重ねた声の高さは、重ねた音から重ねる前の音を引いた差（声だけ）のスペクトルの重心で見る。
//! 窓をつなぐピッチシフターは、正弦波では中心の左右 20Hz（窓の長さの逆数）に分かれて見えるため、
//! 1 つの周波数の強さではなく重心で比べる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<f32> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
        .iter()
        .map(|f| f[0])
        .collect()
}

/// `from`〜`to` 秒の `hz` の成分の大きさ（Goertzel）。
fn tone_at(pcm: &[f32], from: f32, to: f32, hz: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let w = 2.0 * std::f32::consts::PI * hz / SR as f32;
    let k = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for f in &pcm[a..b] {
        let s0 = f + k * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - k * s1 * s2).max(0.0).sqrt() / (b - a) as f32
}

/// `lo`〜`hi`（Hz）の範囲のスペクトルの重心（Hz）。範囲に音がなければ `None`。
fn centroid(pcm: &[f32], lo: f32, hi: f32) -> Option<f32> {
    let (mut sum, mut weighted) = (0.0f32, 0.0f32);
    let mut hz = lo;
    while hz <= hi {
        let e = tone_at(pcm, 0.5, 1.5, hz).powi(2);
        sum += e;
        weighted += e * hz;
        hz += 2.0;
    }
    (sum > 1e-7).then(|| weighted / sum)
}

/// `lo`〜`hi`（Hz）の範囲のエネルギーの合計。
fn band_energy(pcm: &[f32], lo: f32, hi: f32) -> f32 {
    let mut sum = 0.0;
    let mut hz = lo;
    while hz <= hi {
        sum += tone_at(pcm, 0.5, 1.5, hz).powi(2);
        hz += 2.0;
    }
    sum
}

/// 重ねた音から重ねる前の音を引いた差（声だけ）。
fn voices(dry: &str, wet: &str) -> Vec<f32> {
    let a = render(dry);
    let b = render(wet);
    a.iter().zip(&b).map(|(x, y)| y - x).collect()
}

fn assert_near(got: Option<f32>, want: f32, msg: &str) {
    let got = got.unwrap_or_else(|| panic!("{msg}: 声が出ていない"));
    assert!(
        (got - want).abs() < 10.0,
        "{msg}: {got} Hz（期待 {want} Hz）"
    );
}

/// c4 / e4 / g4 / c5 の周波数。
const C4: f32 = 261.626;
const E4: f32 = 329.628;
const G4: f32 = 391.995;
const C5: f32 = 523.251;

#[test]
fn default_leaves_the_sound_unchanged() {
    let base = render("#synth va\nA t120 @3 o4 c1");
    let with = render("#synth va\nA t120 @3 %harm_mode=0 %harm_int=40 %harm_key=5 o4 c1");
    assert_eq!(base, with, "harm=0 のままなら他の harm_* は効かない");
}

#[test]
fn fixed_mode_adds_an_octave_voice_and_keeps_the_original() {
    let dry = "#synth va\nA t120 @3 o4 c1";
    let wet = "#synth va\nA t120 @3 %harm=100 %harm_mode=0 %harm_int=36 o4 c1";
    // 声だけを見ると 1 オクターブ上（c5）
    assert_near(centroid(&voices(dry, wet), 400.0, 700.0), C5, "+12 半音");
    // 元の c4 はそのまま残る（センド型）
    let kept = tone_at(&render(wet), 0.5, 1.5, C4) / tone_at(&render(dry), 0.5, 1.5, C4);
    assert!((kept - 1.0).abs() < 0.15, "元の c4: {kept}");
}

#[test]
fn scale_mode_stays_in_key() {
    // ハ長調で、c の 3 度上（+2 段）は e、e の 3 度上は g（短 3 度。固定の半音では同じ幅にしかならない）
    let on = |note: &str| {
        voices(
            &format!("#synth va\nA t120 @3 o4 {note}1"),
            &format!("#synth va\nA t120 @3 %harm=100 %harm_int=26 o4 {note}1"),
        )
    };
    assert_near(centroid(&on("c"), 280.0, 480.0), E4, "c の 3 度上");
    assert_near(centroid(&on("e"), 330.0, 520.0), G4, "e の 3 度上");
}

#[test]
fn scale_follows_the_key_setting() {
    // ト長調（harm_key=7）で g の 3 度上は b（+4）
    let v = voices(
        "#synth va\nA t120 @3 o4 g1",
        "#synth va\nA t120 @3 %harm=100 %harm_int=26 %harm_key=7 o4 g1",
    );
    assert_near(centroid(&v, 400.0, 600.0), 493.883, "ト長調の g の 3 度上");
}

#[test]
fn second_voice_is_off_by_default_and_follows_when_set() {
    let dry = "#synth va\nA t120 @3 o4 c1";
    let one = "#synth va\nA t120 @3 %harm=100 %harm_mode=0 %harm_int=36 o4 c1";
    let two = "#synth va\nA t120 @3 %harm=100 %harm_mode=0 %harm_int=36 %harm_int2=31 o4 c1";
    // 2 声目（+7 半音 = g4）は、1 声目のみの音には出ない。1 声目の帯（c5）は外して見る
    let (e1, e2) = (
        band_energy(&voices(dry, one), 360.0, 430.0),
        band_energy(&voices(dry, two), 360.0, 430.0),
    );
    assert!(
        e2 > e1 * 5.0,
        "2 声目の帯のエネルギー: 1 声 {e1}、2 声 {e2}"
    );
    assert_near(centroid(&voices(dry, two), 360.0, 430.0), G4, "2 声目");
}

#[test]
fn the_harmonized_sound_stays_bounded() {
    let out = render(
        "#synth va\nA t120 @1 %harm=100 %harm_int=31 %harm_int2=26 %harm_det=20 o3 l4 'c e g' 'f a >c' 'g b >d'",
    );
    for f in &out {
        assert!(f.is_finite() && f.abs() < 4.0, "{f}");
    }
}
