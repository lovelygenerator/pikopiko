//! 物理モデルの弦（`va` の `@17`）：曲から鳴らしたときの振る舞い（単音・和音・ポリフォニック・層）と、
//! 遅延線を使うトラックにだけ用意すること。音程・減衰・弾く位置の数値は `engine/source/waveguide.rs` の単体テスト。
#![cfg(feature = "va")]

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), 48_000, 0)
}

fn peak(pcm: &[[f32; 2]]) -> f32 {
    pcm.iter().flatten().fold(0.0f32, |a, v| a.max(v.abs()))
}

fn rms(pcm: &[[f32; 2]]) -> f32 {
    (pcm.iter().map(|f| f[0] * f[0]).sum::<f32>() / pcm.len().max(1) as f32).sqrt()
}

/// 単音・パラフォニックの和音・ポリフォニックのどれでも鳴り、大きすぎない。
#[test]
fn string_sounds_in_every_voice_mode() {
    for src in [
        "#synth va\nA t120 @17 o3 l8 c e g >c< g e c4",
        "#synth va\nA t120 @17 o3 l2 'c e g' 'f a >c<'",
        "#synth va\nA t120 @17 %poly=1 o3 l2 'c e g' 'f a >c<'",
    ] {
        let pcm = render(src);
        let p = peak(&pcm);
        assert!(p > 0.05 && p < 1.0, "{src}: 最大 {p}");
    }
}

/// はじいた音は、押したままでも時間とともに消えていく（オルガンのように伸びない）。
#[test]
fn plucked_note_decays_while_held() {
    let pcm = render("#synth va\nA t60 @17 %str_decay=100 o3 c1");
    let early = rms(&pcm[2_400..12_000]);
    let late = rms(&pcm[150_000..170_000]);
    assert!(late < early * 0.1, "{early} → {late}");
}

/// 弦を使うトラックにだけ遅延線を用意するため、翻訳がトラックごとの音色を音源へ知らせる。
#[test]
fn compiler_tells_which_tracks_use_which_tones() {
    let (song, diags) =
        pikopiko::synth::compile("#synth va\nA @17 o3 c4\nB @1 o4 c4 @17 c4\nC @3 o4 c4");
    assert!(diags.is_empty(), "{diags:?}");
    let t = &song.unwrap().synths[0].track_tones;
    assert!(t[0].contains(&17));
    assert!(t[1].contains(&17) && t[1].contains(&1));
    assert!(!t[2].contains(&17));
}

/// 層の隠れたトラックで弦を使っても鳴る（層のトラックにも遅延線を用意する）。
#[test]
fn string_works_as_a_layer() {
    let with = render(
        "#synth va\n@layer pluck = @17 %lay_level=100\nA t120 @3 %gain=0 @layer2 pluck o3 l4 c e g",
    );
    assert!(peak(&with) > 0.05, "{}", peak(&with));
}

/// 同じ曲は毎回同じ音（励振のノイズは種の決まった乱数）。
#[test]
fn same_song_renders_the_same() {
    let src = "#synth va\nA t120 @17 %poly=1 o3 l8 c e g e c4 'c e g'2";
    assert_eq!(render(src), render(src));
}

/// ギターの奏法は `@17` では弦の中で作る：ミュートした刻みは短く、フィードバックで伸ばした音は消えない。
#[test]
fn techniques_work_on_the_string() {
    let open = render("#synth va\nA t120 @17 o2 l8 e e e e");
    let muted = render("#synth va\nA t120 @17 %mute=100 o2 l8 e e e e");
    // 8 分音符の後半（音の頭から 0.12〜0.24 秒）が、ミュートしたほうがずっと小さい
    let tail = |p: &[[f32; 2]]| rms(&p[5_760..11_520]);
    assert!(
        tail(&muted) < tail(&open) * 0.3,
        "{} {}",
        tail(&muted),
        tail(&open)
    );
    let plain = render("#synth va\nA t60 @17 %str_decay=120 o3 g1 g1");
    let fed = render("#synth va\nA t60 @17 %str_decay=120 %fbk=100 %fbk_time=300 o3 g1&g1");
    let late = |p: &[[f32; 2]]| rms(&p[(3.5 * 48_000.0) as usize..(3.9 * 48_000.0) as usize]);
    assert!(
        late(&fed) > late(&plain) * 3.0,
        "{} {}",
        late(&fed),
        late(&plain)
    );
}

/// スライド：ポルタメント（`{c e}`）は弾き直さずに弦の長さを動かす（終わり近くでは、c より e の
/// 成分がずっと大きい）。
#[test]
fn portamento_slides_without_replucking() {
    let pcm = render("#synth va\nA t240 @17 %str_decay=200 o3 {c e}1 r1");
    let s: Vec<f64> = pcm[(0.9 * 48_000.0) as usize..(0.98 * 48_000.0) as usize]
        .iter()
        .map(|f| f64::from(f[0]))
        .collect();
    // 周波数 `hz` の大きさ（Goertzel）
    let power = |hz: f64| {
        let coef = 2.0 * (core::f64::consts::TAU * hz / 48_000.0).cos();
        let (mut s1, mut s2) = (0.0, 0.0);
        for &v in &s {
            let s0 = v + coef * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        s1 * s1 + s2 * s2 - coef * s1 * s2
    };
    let (c, e) = (power(130.81), power(164.81));
    assert!(e > c * 10.0, "e {e} / c {c}");
}
