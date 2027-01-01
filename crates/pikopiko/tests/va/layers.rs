//! `va` の 3 層の音色（`@layer 名前 = 音色`、`@layer2`・`@layer3`）。
//!
//! 層は翻訳のときに親の演奏を写した隠れたトラックになり、音源は層を親のエフェクトの前に足す。
//! ここでは、層を足しても層を使わない曲の音が変わらないこと、写した演奏がずれないこと、層の値
//! （音量・範囲・音程・遅れ）が効くこと、親にそろえること（`humanize`）、診断を確かめる。
#![cfg(feature = "va")]

use super::util::SR;
use pikopiko::EventKind;

fn compile(src: &str) -> pikopiko::Song {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(
        diags.iter().all(|d| !d.is_error()),
        "{:?}",
        diags.iter().map(|d| d.message()).collect::<Vec<_>>()
    );
    song.unwrap()
}

fn render(src: &str) -> Vec<[f32; 2]> {
    pikopiko::synth::render(&compile(src), SR, 0)
}

/// `#synth va` の曲にする（`#synth` は層の定義より前に書く）。
fn va(body: &str) -> String {
    format!("#synth va\n{body}")
}

fn codes(src: &str) -> Vec<String> {
    let (_, diags) = pikopiko::synth::compile(src);
    diags.iter().map(|d| d.code.to_string()).collect()
}

fn max_diff(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(x, y)| (x[0] - y[0]).abs().max((x[1] - y[1]).abs()))
        .fold(0.0, f32::max)
}

fn rms(a: &[[f32; 2]]) -> f32 {
    (a.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>() / (2 * a.len().max(1)) as f32).sqrt()
}

const BASE: &str = "A t120 @1 %voices=5 %cutoff=100 %humanize=30 o4 l4 c e g 'c e g'2";

/// 層の音量を 0 にすると、層のない曲とサンプル単位で同じ（層はエフェクトの前に足すだけ）。
#[test]
fn silent_layer_is_the_same_as_no_layer() {
    let plain = render(&va(BASE));
    let layered = render(&va(&format!(
        "@layer body = @13 %wt=2 %cutoff=70 %lay_level=0\n{}",
        BASE.replace("A t120", "A t120 @layer2 body")
    )));
    assert_eq!(max_diff(&plain, &layered), 0.0);
}

/// 層を外した（`off`）トラックも、層のない曲と同じ。
#[test]
fn layer_off_from_the_start_is_the_same_as_no_layer() {
    let plain = render(&va(BASE));
    let off = render(&va(&format!(
        "@layer body = @13 %wt=2\n{}",
        BASE.replace("A t120", "A t120 @layer2 body @layer2 off")
    )));
    assert_eq!(max_diff(&plain, &off), 0.0);
}

/// 層は親の演奏を写す：音符の位置・長さ・強さ・鍵盤が同じで、音色は層の定義から取る。
#[test]
fn hidden_track_copies_the_performance() {
    let song = compile(&va(
        "@layer body = @13 %wt=2\nA t120 @1 @layer2 body o4 l8 v12 c d k2 e r 'c e g'4 v8 f&g",
    ));
    assert_eq!(song.tracks, vec!["A".to_string(), "A:2".to_string()]);
    assert_eq!(song.layer_parent(1), Some(0));
    assert_eq!(song.layer_parent(0), None);
    let notes = |t: u8| -> Vec<(u64, String)> {
        song.events
            .iter()
            .filter(|e| e.track == t)
            .filter(|e| {
                matches!(
                    e.kind,
                    EventKind::NoteOn { .. } | EventKind::NoteOff | EventKind::Chord { .. }
                )
            })
            .map(|e| (e.tick, format!("{:?}", e.kind)))
            .collect()
    };
    assert_eq!(notes(0), notes(1));
    // 音色：親は @1、層は @13（ウェーブテーブル）
    let tone = |t: u8| {
        song.events.iter().find_map(|e| match e.kind {
            EventKind::Tone(n) if e.track == t => Some(n),
            _ => None,
        })
    };
    assert_eq!(tone(0), Some(1));
    assert_eq!(tone(1), Some(13));
}

/// 層を外した後に始まる音は写さない。外す前の音は親と同じ所で離す。
#[test]
fn layer_off_stops_copying_new_notes() {
    let song = compile(&va(
        "@layer body = @13\nA t120 @1 @layer2 body o4 l4 c d @layer2 off e f",
    ));
    let ons = song
        .events
        .iter()
        .filter(|e| e.track == 1 && matches!(e.kind, EventKind::NoteOn { .. }))
        .count();
    assert_eq!(ons, 2);
}

/// 層は音を足す。鍵盤の範囲の外の音では鳴らない。
#[test]
fn layer_adds_sound_only_inside_its_key_range() {
    let plain = render(&va(BASE));
    let inside = render(&va(&format!(
        "@layer body = @13 %wt=2\n{}",
        BASE.replace("A t120", "A t120 @layer2 body")
    )));
    // 層の音が足されている（全体の仕上げのリミッターがあるので、音量の比ではなく差で見る）
    assert!(max_diff(&plain, &inside) > 0.01);
    // 範囲を高い鍵盤だけにすると、o4 の音には鳴らない
    let outside = render(&va(&format!(
        "@layer body = @13 %wt=2 %lay_key_lo=100\n{}",
        BASE.replace("A t120", "A t120 @layer2 body")
    )));
    assert_eq!(max_diff(&plain, &outside), 0.0);
    // 強さの範囲の外も鳴らない
    let soft = render(&va(&format!(
        "@layer body = @13 %wt=2 %lay_vel_hi=5\n{}",
        BASE.replace("A t120", "A t120 @layer2 body")
    )));
    assert_eq!(max_diff(&plain, &soft), 0.0);
}

/// 同じ音色を層に重ねると、`humanize` のずれも親と同じになり、音は親の 2 倍になる
/// （層が親の乱数の状態を写すため。写さなければ遅れと音程がずれて 2 倍にならない）。
#[test]
fn same_timbre_layer_doubles_the_parent_with_the_same_humanize() {
    let timbre = "@1 %voices=5 %cutoff=100 %humanize=30";
    let one = render(&va(&format!(
        "A t120 %master=50 {timbre} o4 l4 c e g 'c e g'2"
    )));
    let two = render(&va(&format!(
        "@layer same = {timbre}\nA t120 %master=50 {timbre} @layer2 same o4 l4 c e g 'c e g'2"
    )));
    let doubled: Vec<[f32; 2]> = one.iter().map(|f| [f[0] * 2.0, f[1] * 2.0]).collect();
    let peak = one.iter().map(|f| f[0].abs()).fold(0.0, f32::max);
    assert!(peak > 0.01);
    assert!(
        max_diff(&doubled, &two) < peak * 0.02,
        "差 {} / 最大 {}",
        max_diff(&doubled, &two),
        peak
    );
}

/// `hum_time` の遅れも親と同じになり、同じ音色の層は親の 2 倍の音になる。
#[test]
fn same_timbre_layer_follows_the_parent_hum_time() {
    let timbre = "@1 %voices=5 %cutoff=100 %humanize=30 %hum_time=100";
    let one = render(&va(&format!(
        "A t120 %master=50 {timbre} o4 l16 c c c c e e e e"
    )));
    let two = render(&va(&format!(
        "@layer same = {timbre}\nA t120 %master=50 {timbre} @layer2 same o4 l16 c c c c e e e e"
    )));
    let doubled: Vec<[f32; 2]> = one.iter().map(|f| [f[0] * 2.0, f[1] * 2.0]).collect();
    let peak = one.iter().map(|f| f[0].abs()).fold(0.0, f32::max);
    assert!(peak > 0.01);
    assert!(
        max_diff(&doubled, &two) < peak * 0.02,
        "差 {} / 最大 {}",
        max_diff(&doubled, &two),
        peak
    );
}

/// `lay_semi` は 1 オクターブ上で鳴らす：層だけを鳴らした音の高さが 2 倍。
#[test]
fn lay_semi_shifts_the_layer() {
    let song = |semi: u32| {
        format!(
            "#synth va\n@layer up = @3 %lay_semi={semi}\nA t120 @3 %lay_level=100 @layer2 up %gain=0 o4 a1"
        )
    };
    // 親の音量 0（%gain=0）で、層の音だけを聞く
    let zero_crossings = |pcm: &[[f32; 2]]| {
        pcm[SR as usize / 4..SR as usize]
            .windows(2)
            .filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0)
            .count()
    };
    let base = zero_crossings(&render(&song(48)));
    let up = zero_crossings(&render(&song(60)));
    assert!(base > 0);
    let ratio = up as f32 / base as f32;
    assert!((ratio - 2.0).abs() < 0.1, "比 {ratio}");
}

/// `lay_delay` は層の頭を遅らせる：遅らせた分の間は、層だけの曲では音がない。
#[test]
fn lay_delay_delays_the_layer() {
    let src = "#synth va\n@layer late = @3 %lay_delay=100\nA t120 @3 %gain=0 @layer2 late o4 a1";
    let pcm = render(src);
    let early = rms(&pcm[..(SR as usize) * 9 / 100]);
    let later = rms(&pcm[(SR as usize) * 15 / 100..(SR as usize) / 2]);
    assert!(early < 1e-6, "{early}");
    assert!(later > 1e-3, "{later}");
}

#[test]
fn diagnostics() {
    // 定義していない層・同じ名前・番号の誤り・名前がない・音符を書いた中身・使っていない層
    assert!(codes("#synth va\nA @layer2 nope c").contains(&"E0419".to_string()));
    assert!(
        codes("#synth va\n@layer a = @1\n@layer a = @2\nA @layer2 a c")
            .contains(&"E0420".to_string())
    );
    assert!(codes("#synth va\n@layer a = @1\nA @layer4 a c").contains(&"E0232".to_string()));
    assert!(codes("#synth va\n@layer a = @1\nA c @layer2").contains(&"E0232".to_string()));
    assert!(codes("#synth va\n@layer = @1\nA c").contains(&"E0232".to_string()));
    assert!(codes("#synth va\n@layer a = @1 c d\nA @layer2 a c").contains(&"E0421".to_string()));
    assert!(codes("#synth va\n@layer a = @1\nA c").contains(&"W0118".to_string()));
    // 層を持てない音源では警告だけで、曲はそのまま鳴る
    assert!(codes("@layer a = @1\nA @layer2 a c").contains(&"W0117".to_string()));
    // `off` は名前に使えない
    assert!(codes("#synth va\n@layer off = @1\nA c").contains(&"E0224".to_string()));
}

/// 層を写すのは、選んだトラック（親）だけ。ほかのトラックは変わらない。
#[test]
fn other_tracks_are_untouched() {
    let song =
        compile("#synth va\n@layer body = @13\nA t120 @1 o4 c\nB @2 @layer3 body o3 e\nC @3 o5 g");
    assert_eq!(song.tracks, vec!["A", "B", "C", "B:3"]);
    assert_eq!(song.layer_parent(3), Some(1));
}

/// マクロのつまみ：0 のあいだは行き先を書いても音が変わらない。上げると行き先が動く。
/// 層にも値が写る（隠れたトラックに `macro1` のイベントがある）。
#[test]
fn macro_knob_moves_its_destinations_and_reaches_layers() {
    let plain = render(&va("A t120 @1 %cutoff=40 o3 l8 [c c >c< c]2"));
    let at_zero = render(&va(
        "A t120 @1 %cutoff=40 %mc1_dst1=1 %mc1_amt1=200 o3 l8 [c c >c< c]2",
    ));
    assert_eq!(max_diff(&plain, &at_zero), 0.0);
    let turned = render(&va(
        "A t120 @1 %cutoff=40 %mc1_dst1=1 %mc1_amt1=200 %macro1=100 o3 l8 [c c >c< c]2",
    ));
    assert!(max_diff(&plain, &turned) > 0.01);
    // 明るくなる：隣り合うサンプルの差（高域の目安）が大きい
    let hf = |p: &[[f32; 2]]| p.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).sum::<f32>();
    assert!(hf(&turned) > hf(&plain) * 1.2);
    let song = compile(&va(
        "@layer body = @13\nA t120 @1 @layer2 body %macro1=60 o4 c",
    ));
    assert!(song
        .events
        .iter()
        .any(|e| e.track == 1 && matches!(e.kind, EventKind::Param { value: 60, .. })));
}

/// 同時発音数：既定（16）は書かない曲と同じ。余韻の長い音を 18 個重ねると、16 と 20 で鳴り方が変わり、
/// 8 にすると古い音が早く使い回される。
#[test]
fn poly_voices_limits_the_voices() {
    let notes = "o3 l16 c d e f g a b >c d e f g a b >c d e f";
    let src = |n: &str| va(&format!("A t120 @3 %poly=1 %release=200 {n} {notes} r1"));
    let default = render(&src(""));
    assert_eq!(max_diff(&default, &render(&src("%poly_voices=16"))), 0.0);
    assert!(max_diff(&default, &render(&src("%poly_voices=20"))) > 1e-4);
    assert!(max_diff(&default, &render(&src("%poly_voices=8"))) > 1e-4);
}

/// ダンパーペダル `pedal` は演奏のパラメータとして層にも写す：層の定義が `%pedal=1` でも、
/// 親に `%pedal=0` と書いた所で層の響きも止まる（弦を層で重ねた音色のダンパー）。
#[test]
fn parent_pedal_release_stops_the_layers() {
    let timbre = "@17 %poly=1 %pedal=1 %str_decay=200 %decay=80 %sustain=90 %release=20";
    // 0.5 秒鳴らして離し、ペダルを踏んだまま 1 秒待ってから（`cut` のときだけ）ペダルを離す
    let song = |cut: &str| {
        render(&va(&format!(
            "@layer string = {timbre}\nA t120 {timbre} @layer2 string o4 l4 e r2 {cut} r1 r1"
        )))
    };
    let layered_keep = song("");
    let layered_cut = song("%pedal=0");
    // ペダルを離した 0.5 秒後からの 1 秒
    let tail = |pcm: &[[f32; 2]]| rms(&pcm[SR as usize * 2..SR as usize * 3]);
    assert!(
        tail(&layered_keep) > 0.001,
        "踏んだままなら響く: {}",
        tail(&layered_keep)
    );
    assert!(
        tail(&layered_cut) < tail(&layered_keep) * 0.05,
        "親のペダルで層も止まる: {} / {}",
        tail(&layered_cut),
        tail(&layered_keep)
    );
}
