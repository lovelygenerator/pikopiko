//! `va` のスタッター（`%stut`・`%stut_gate`）。何もしない値では音が変わらないこと、
//! 録った区間を拍に合わせて繰り返すこと、鳴らす割合で休みができること、値の範囲を確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn max_diff(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x[0] - y[0]).abs().max((x[1] - y[1]).abs()))
        .fold(0.0, f32::max)
}

fn at(pcm: &[[f32; 2]], from: f32, to: f32) -> &[[f32; 2]] {
    &pcm[(from * SR as f32) as usize..(to * SR as f32) as usize]
}

/// 120 BPM の 4 分音符 = 0.5 秒。2 秒の時点（5 つ目の音の頭）でスタッターを入れる。
fn song(stut: &str) -> String {
    format!("#synth va\nA t120 @1 %attack=0 %release=1 o3 l4 c d e f {stut} g a b > c")
}

#[test]
fn neutral_values_do_not_change_the_sound() {
    let plain = render(&song(""));
    let zeros = render(&song("%stut=0 %stut_gate=100 %ord_stut=9"));
    assert_eq!(max_diff(&plain, &zeros), 0.0);
}

#[test]
fn out_of_range_values_are_rejected() {
    for bad in ["%stut=97", "%stut_gate=0", "%stut_gate=101", "%ord_stut=10"] {
        let (_, diags) = pikopiko::synth::compile(&song(bad));
        assert!(!diags.is_empty(), "{bad}");
    }
}

/// 入れた拍の音を録り（そのまま鳴る）、そのあとは同じ区間を繰り返す。
#[test]
fn repeats_the_recorded_span() {
    let plain = render(&song(""));
    let st = render(&song("%stut=4"));
    // 録っている間（2.0〜2.5 秒）は元の音のまま
    assert!(max_diff(at(&plain, 2.0, 2.5), at(&st, 2.0, 2.5)) < 1e-6);
    // そのあと（2.5〜3.0、3.0〜3.5 秒）は 2.0〜2.5 秒の音の繰り返し（継ぎ目の 1ms は除く）
    let rec = at(&st, 2.002, 2.498);
    assert!(max_diff(rec, at(&st, 2.502, 2.998)) < 1e-6);
    assert!(max_diff(rec, at(&st, 3.002, 3.498)) < 1e-6);
    // 元の曲ではこの区間に別の音（a）が鳴っているので、確かに変わっている
    assert!(max_diff(at(&plain, 2.502, 2.998), rec) > 0.01);
}

/// 鳴らす割合を 50% にすると、繰り返しの後半が休みになる。
#[test]
fn gate_leaves_a_rest_in_each_repeat() {
    let st = render(&song("%stut=4 %stut_gate=50"));
    let sounding = at(&st, 2.502, 2.74);
    let rest = at(&st, 2.76, 2.998);
    assert!(sounding.iter().any(|f| f[0].abs() > 0.01));
    assert!(rest.iter().all(|f| f[0] == 0.0 && f[1] == 0.0));
}

/// 音長を変えると、その長さで録り直す（8 分音符なら 0.25 秒で繰り返す）。
#[test]
fn note_value_sets_the_span() {
    let st = render(&song("%stut=8"));
    assert!(max_diff(at(&st, 2.252, 2.498), at(&st, 2.502, 2.748)) < 1e-6);
}

/// `%stut=0` に戻すと元の音に戻る。
#[test]
fn switching_off_returns_to_the_live_sound() {
    let plain = render("#synth va\nA t120 @1 %attack=0 %release=1 o3 l4 c d e f g a b > c");
    let st =
        render("#synth va\nA t120 @1 %attack=0 %release=1 o3 l4 c d e f %stut=4 g a %stut=0 b > c");
    assert!(max_diff(at(&plain, 3.1, 4.0), at(&st, 3.1, 4.0)) < 1e-6);
}
