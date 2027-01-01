//! `va` を含む音源の組み合わせ：層の隠れたトラックが親の音源の中のチャンネルを指すこと、遅れの違う音源
//! （`va` の先読みのリミッターとチップ）の音が時刻どおりにそろうこと。
#![cfg(feature = "va")]

use super::util::SR;
use pikopiko::{EventKind, Song};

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

// 音源をまたぐバス・出口（曲全体のミキサー）

/// `src` の誤りでない診断のコード。
fn codes(src: &str) -> Vec<String> {
    pikopiko::synth::compile(src)
        .1
        .iter()
        .map(|d| d.code.to_string())
        .collect()
}

/// 2 つの音の差の最大。
fn worst(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    let at = |v: &[[f32; 2]], i: usize| v.get(i).copied().unwrap_or([0.0; 2]);
    (0..a.len().max(b.len()))
        .flat_map(|i| (0..2).map(move |c| (at(a, i)[c] - at(b, i)[c]).abs()))
        .fold(0.0, f32::max)
}

const BASS: &str = "t140 v8 @1 o2 l8 c c g g c c g g";
const LEAD: &str = "t140 v6 o5 l8 c e g e c e g e";

/// バスと出口の隠れたトラックは、どの音源にも属さない曲全体のミキサーのトラック。
#[test]
fn cross_synth_bus_is_a_mix_track() {
    let s = compile(&format!(
        "#synth ay A-C\n#synth va D\n#bus glue %fader=80\nA {LEAD} %bus=glue\nD {BASS} %bus=glue"
    ));
    assert_eq!(s.tracks, ["A", "B", "C", "D", "#glue"]);
    assert_eq!(s.track_synths[4], pikopiko::MIX_TRACK);
    assert!(s.is_mix_track(4));
    assert_eq!(s.synth_index(4), None);
    // 音源ごとのチャンネルには入らない
    assert_eq!(s.synth_tracks(1), vec![3]);
}

/// 何もしないバスへ送っても、送らないときと同じ音（どちらの音源が先頭でも。送りの大きさは `master` の比でそろう）。
#[test]
fn neutral_bus_keeps_the_sound() {
    for (head, tail, ht, tt) in [("ay A-C", "va D", "A", "D"), ("va A", "ay B-D", "A", "B")] {
        let (hp, tp) = if head.starts_with("va") {
            (BASS, LEAD)
        } else {
            (LEAD, BASS)
        };
        let plain = render(&compile(&format!(
            "#synth {head}\n#synth {tail}\n{ht} {hp}\n{tt} {tp}"
        )));
        let bused = render(&compile(&format!(
            "#synth {head}\n#synth {tail}\n#bus glue\n{ht} %bus=glue {hp}\n{tt} %bus=glue {tp}"
        )));
        assert!(plain.iter().any(|f| f[0].abs() > 0.01));
        let d = worst(&plain, &bused);
        assert!(d < 1e-5, "{head} + {tail}: 差 {d}");
    }
}

/// バスの値は、両方の音源から送った音に効く（`fader` 0 なら、送ったトラックの音は消える）。
#[test]
fn bus_effects_apply_to_every_synth() {
    let muted = render(&compile(&format!(
        "#synth ay A-C\n#synth va D\n#bus glue %fader=0\nA %bus=glue {LEAD}\nD %bus=glue {BASS}"
    )));
    assert!(muted.iter().all(|f| f[0].abs() < 1e-6 && f[1].abs() < 1e-6));
    // 片方だけ送れば、もう片方の音は残る
    let half = render(&compile(&format!(
        "#synth ay A-C\n#synth va D\n#bus glue %fader=0\nA {LEAD}\nD %bus=glue {BASS}"
    )));
    let lead = render(&compile(&format!("#synth ay A-C\n#synth va D\nA {LEAD}")));
    let d = worst(&half, &lead);
    assert!(d < 1e-5, "差 {d}");
}

/// 出口は、つなぐと全体から分かれ、全体と出口を足すとつながないときの音に戻る（リミッターを外したとき）。
#[test]
fn cross_synth_out_splits_from_the_main_mix() {
    let src = format!(
        "#synth ay A-C\n#synth va D\n#out drums\nA %out=drums {LEAD}\nD %out=drums {BASS}\nB t140 v6 o4 l2 c g"
    );
    let song = std::sync::Arc::new(compile(&src));
    let run = |route: bool| {
        let mut p = pikopiko::synth::player(song.clone(), SR);
        p.set_master_limiter(false);
        if route {
            assert!(p.route_out(0, true));
        }
        let mut main = vec![[0.0f32; 2]; 24_000];
        let mut outs = vec![[0.0f32; 2]; 24_000];
        p.render_outs(&mut main, &mut outs);
        (main, outs)
    };
    let (whole, _) = run(false);
    let (main, outs) = run(true);
    let energy = |v: &[[f32; 2]]| v.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>();
    assert!(energy(&outs) > 1.0, "出口に音が入る");
    let sum: Vec<[f32; 2]> = main
        .iter()
        .zip(&outs)
        .map(|(a, b)| [a[0] + b[0], a[1] + b[1]])
        .collect();
    let d = worst(&sum, &whole);
    assert!(d < 1e-5, "差 {d}");
}

/// 番号のバスは同じ音源のトラックへだけ送れる。別の音源のトラックへは E0507。
#[test]
fn numbered_bus_stays_within_a_synth() {
    assert!(codes("#synth ay A-C\n#synth va D-E\nD %bus=5 c\nE r").is_empty());
    assert_eq!(
        codes("#synth ay A-C\n#synth va D-E\nA %bus=5 c\nE r"),
        ["E0507"]
    );
}

/// イベント列バイナリ（マイコン）は、組み合わせた曲のバス・出口を書き出さない。
#[test]
fn binary_refuses_cross_synth_buses() {
    let s = compile("#synth ay A-C\n#synth ay D\n#bus glue\nA %bus=glue c\nD c");
    assert!(matches!(
        pikopiko::export::binary::encode(&s),
        Err(pikopiko::export::binary::EncodeError::SynthBus)
    ));
    let plain = compile("#synth ay A-C\n#synth ay D\nA c\nD c");
    assert!(pikopiko::export::binary::encode(&plain).is_ok());
}
