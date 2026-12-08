//! `va` を含む音源の組み合わせ：層の隠れたトラックが親の音源の中のチャンネルを指すこと、遅れの違う音源
//! （`va` の先読みのリミッターとチップ）の音が時刻どおりにそろうこと。
#![cfg(feature = "va")]

use pikopiko::{EventKind, Song};

const SR: u32 = 48_000;

fn compile(src: &str) -> Song {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(
        diags.iter().all(|d| !d.is_error()),
        "{:?}",
        diags.iter().map(|d| d.message()).collect::<Vec<_>>()
    );
    song.unwrap()
}

fn render(song: &Song) -> Vec<[f32; 2]> {
    pikopiko::synth::render(song, SR, 0)
}

const VA_PART: &str = "t140 v8 @1 @layer2 body o4 l4 c e g c";
const AY_PART: &str = "t140 v6 o5 l8 c e g e c e g e";

#[test]
fn layer_link_points_at_the_parents_channel() {
    // va は D（va のチャンネル 0）。層の隠れたトラックは va に属し、親のチャンネル 0 を指す
    let song = compile(&format!(
        "#synth ay A-C\n#synth va D\n@layer body = @13 %wt=2\nA {AY_PART}\nD {VA_PART}"
    ));
    assert_eq!(song.tracks.last().map(String::as_str), Some("D:2"));
    let hidden = song.tracks.len() - 1;
    assert_eq!(song.track_synths[hidden], 1);
    assert_eq!(song.synth_tracks(1), vec![3, hidden]);
    let lay_of = pikopiko::synth::find(pikopiko::synth::all(), "va")
        .and_then(|s| s.param_index("lay_of"))
        .unwrap() as u16;
    let link = song.events.iter().find_map(|e| match e.kind {
        EventKind::Param { id, value } if id == lay_of && usize::from(e.track) == hidden => {
            Some(value)
        }
        _ => None,
    });
    assert_eq!(link, Some(1));
}

/// 組み合わせた曲は、`va` だけの曲とチップだけの曲の和と同じ（`va` の遅れに合わせてチップの音を遅らせ、
/// 曲の頭で遅れの分を読み飛ばすので、どちらも曲の時刻どおりに鳴る）。
#[test]
fn latency_is_aligned_between_synths() {
    let multi = render(&compile(&format!(
        "#synth ay A-C\n#synth va D\n@layer body = @13 %wt=2\nA {AY_PART}\nD {VA_PART}"
    )));
    let ay = render(&compile(&format!("#synth ay\nA {AY_PART}")));
    let va = render(&compile(&format!(
        "#synth va\n@layer body = @13 %wt=2\nA {VA_PART}"
    )));
    let at = |v: &[[f32; 2]], i: usize| v.get(i).copied().unwrap_or([0.0; 2]);
    // チップだけの曲は曲の終わりで書き出しを止めるが、組み合わせた曲では `va` の余韻の間もチップが進む
    // （音を止めた後の直流を除くフィルターの減衰が少し残る）。両方が鳴っている間で比べる
    let n = ay.len().min(va.len());
    assert!(multi.len() >= va.len());
    let mut worst = 0.0f32;
    for i in 0..n {
        for c in 0..2 {
            worst = worst.max((at(&multi, i)[c] - at(&ay, i)[c] - at(&va, i)[c]).abs());
        }
    }
    assert!(worst < 1e-5, "差 {worst}");
    assert!(ay.iter().any(|f| f[0].abs() > 0.01));
    assert!(va.iter().any(|f| f[0].abs() > 0.01));
}
