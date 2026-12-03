//! `va` のモジュレーションの配線（LFO の行き先 10〜14 と、スロット `mod1_*`〜`mod4_*`）。
//! スロットを使わなければ音は変わらないこと、ソースごとに期待どおりに効くこと、
//! 範囲外の値を診断で弾くことを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn compile(src: &str) -> (Option<pikopiko::Song>, Vec<pikopiko::Diagnostic>) {
    pikopiko::synth::compile(src)
}

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn rms(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = ((from * SR as f32) as usize).min(pcm.len());
    let b = ((to * SR as f32) as usize).min(pcm.len());
    if b <= a {
        return 0.0;
    }
    let sum: f32 = pcm[a..b].iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum();
    (sum / (2 * (b - a)) as f32).sqrt()
}

fn max_diff(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x[0] - y[0]).abs().max((x[1] - y[1]).abs()))
        .fold(0.0, f32::max)
}

fn all_finite(pcm: &[[f32; 2]]) -> bool {
    pcm.iter().all(|f| f[0].is_finite() && f[1].is_finite())
}

/// スロットを書かない曲と、ソース「なし」・深さ 0（100）のスロットを書いた曲は、1 サンプルも変わらない。
#[test]
fn unused_slots_do_not_change_the_sound() {
    let base = "#synth va\nA t120 @1 %cutoff=60 %lfo_dest=1 %lfo_depth=40 %rev=20 o4 l4 c e g c";
    let a = render(base);
    let b = render(&base.replace("%rev=20", "%rev=20 %mod1_src=0 %mod1_dst=3 %mod1_amt=200"));
    let c = render(&base.replace("%rev=20", "%rev=20 %mod2_src=5 %mod2_dst=1 %mod2_amt=100"));
    assert_eq!(a, b);
    assert_eq!(a, c);
}

/// 強弱 → フィルター：強く弾いた音ほどフィルターが開き、明るく（大きく）なる。
#[test]
fn velocity_opens_the_filter() {
    let line = |slot: &str| format!("#synth va\nA t120 @1 %cutoff=30 %res=10 {slot} o3 l2 v15 c");
    let plain = render(&line(""));
    let slot = render(&line("%mod1_src=5 %mod1_dst=1 %mod1_amt=200"));
    let (p, s) = (rms(&plain, 0.1, 0.9), rms(&slot, 0.1, 0.9));
    assert!(s > p * 1.1, "強弱でフィルターが開く: {p} → {s}");
    // 弱い音では、開く量が小さい
    let weak = render(&line("%mod1_src=5 %mod1_dst=1 %mod1_amt=200").replace("v15", "v3"));
    let weak_plain = render(&line("").replace("v15", "v3"));
    let gain_strong = s / p;
    let gain_weak = rms(&weak, 0.1, 0.9) / rms(&weak_plain, 0.1, 0.9);
    assert!(gain_strong > gain_weak, "{gain_strong} <= {gain_weak}");
}

/// 鍵盤の高さ → 音量：高い音ほど小さくなる（深さ -100%）。低い音は変わらない。
#[test]
fn key_tracks_the_volume() {
    let line = |slot: &str, oct: &str| format!("#synth va\nA t120 @1 {slot} {oct} l2 c");
    let slot = "%mod1_src=6 %mod1_dst=2 %mod1_amt=0";
    let lo_plain = rms(&render(&line("", "o4")), 0.1, 0.9);
    let hi_plain = rms(&render(&line("", "o6")), 0.1, 0.9);
    let lo = rms(&render(&line(slot, "o4")), 0.1, 0.9);
    let hi = rms(&render(&line(slot, "o6")), 0.1, 0.9);
    // 高さによらず元の大きさはほぼ同じ。スロットを付けると、高い音だけ小さくなる
    assert!(
        (hi_plain / lo_plain - 1.0).abs() < 0.3,
        "{lo_plain} {hi_plain}"
    );
    assert!(hi / lo < 0.85 * hi_plain / lo_plain, "{lo} {hi}");
}

/// 乱数：音を鳴らすたびに値が変わり（音量が違う）、何度書き出しても同じ。
#[test]
fn random_source_changes_per_note_and_is_deterministic() {
    let src = "#synth va\nA t120 @1 %mod1_src=7 %mod1_dst=2 %mod1_amt=0 o4 l4 c r c r c r c r";
    let a = render(src);
    assert_eq!(a, render(src), "同じ曲は同じ音になる");
    let sec = 0.5; // 4 分音符 = 0.5 秒
    let levels: Vec<f32> = (0..4)
        .map(|i| rms(&a, i as f32 * 2.0 * sec + 0.05, i as f32 * 2.0 * sec + 0.45))
        .collect();
    let (min, max) = levels
        .iter()
        .fold((f32::MAX, 0.0f32), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    assert!(max > min * 1.1, "音ごとに音量が違う: {levels:?}");
    assert!(all_finite(&a));
}

/// 音量のエンベロープ・LFO・表情もソースにできる（鳴って、有限で、スロットなしと違う）。
#[test]
fn every_source_works() {
    let base =
        "#synth va\nA t120 @1 %cutoff=50 %lfo_wave=1 %lfo_rate=30 %decay=20 %sustain=40 o4 l2 c e";
    let plain = render(base);
    for s in [1, 2, 3, 4, 5, 6, 7, 8] {
        let slot = format!("%mod1_src={s} %mod1_dst=1 %mod1_amt=200");
        let pcm = render(&base.replace("%cutoff=50", &format!("%cutoff=50 {slot}")));
        assert!(all_finite(&pcm), "src {s}");
        assert!(rms(&pcm, 0.0, 2.0) > 0.0, "src {s}");
        assert!(max_diff(&plain, &pcm) > 1e-4, "src {s} が効いていない");
    }
}

/// 同じ行き先に複数のスロットを向けると足し合わさる（1 つ目だけのときと違う）。
#[test]
fn slots_add_up_on_one_destination() {
    let base = "#synth va\nA t120 @1 %cutoff=30 {} o3 l2 v15 c";
    let one = render(&base.replace("{}", "%mod1_src=5 %mod1_dst=1 %mod1_amt=160"));
    let two = render(&base.replace(
        "{}",
        "%mod1_src=5 %mod1_dst=1 %mod1_amt=160 %mod2_src=5 %mod2_dst=1 %mod2_amt=160",
    ));
    assert!(rms(&two, 0.1, 0.9) > rms(&one, 0.1, 0.9));
}

/// 追加した LFO の行き先 10〜14 が、それぞれ音を変える。
#[test]
fn new_lfo_destinations_change_the_sound() {
    // (行き先, 効かせるのに必要な設定)
    let cases = [
        (10, "%ftype=0 %cutoff=40 %res=30"),
        (11, "%rev=10"),
        (12, "%dly=10"),
        (13, "%tdrive=0"),
        (14, "%osc2=1 %osc2_mix=60"),
    ];
    for (dest, need) in cases {
        let line = |lfo: &str| {
            format!("#synth va\nA t120 @1 {need} {lfo} %lfo_wave=1 %lfo_rate=40 o4 l2 c e")
        };
        let plain = render(&line(""));
        let moved = render(&line(&format!("%lfo_dest={dest} %lfo_depth=100")));
        assert!(all_finite(&moved), "dest {dest}");
        assert!(
            max_diff(&plain, &moved) > 1e-4,
            "行き先 {dest} が効いていない"
        );
    }
}

/// スロットでも同じ行き先が動く（行き先 10〜14）。
#[test]
fn slots_reach_new_destinations() {
    let cases = [
        (10, "%ftype=0 %cutoff=40 %res=30"),
        (11, "%rev=10"),
        (12, "%dly=10"),
        (13, "%tdrive=0"),
        (14, "%osc2=1 %osc2_mix=60"),
    ];
    for (dest, need) in cases {
        let line = |slot: &str| format!("#synth va\nA t120 @1 {need} {slot} o4 l2 v15 c e");
        let plain = render(&line(""));
        let moved = render(&line(&format!(
            "%mod1_src=5 %mod1_dst={dest} %mod1_amt=200"
        )));
        assert!(all_finite(&moved), "dest {dest}");
        assert!(
            max_diff(&plain, &moved) > 1e-4,
            "行き先 {dest} が効いていない"
        );
    }
}

/// 範囲外のソース・行き先・深さは診断で弾く。
#[test]
fn out_of_range_values_are_rejected() {
    for bad in [
        "%lfo_dest=20",
        "%lfo2_dest=20",
        "%mod1_src=13",
        "%mod1_dst=20",
        "%mod4_amt=201",
    ] {
        let (_, diags) = compile(&format!("#synth va\nA @1 {bad} o4 c"));
        assert!(!diags.is_empty(), "{bad} が通った");
    }
    for ok in [
        "%lfo_dest=19",
        "%mod1_src=12",
        "%mod4_dst=19",
        "%mod4_amt=200",
        "%mod2_amt=0",
    ] {
        let (_, diags) = compile(&format!("#synth va\nA @1 {ok} o4 c"));
        assert!(diags.is_empty(), "{ok}: {diags:?}");
    }
}

/// 取扱説明書の例が通る。深さも `%名前=値,音長` で時間変化できる。
#[test]
fn guide_examples_and_amount_ramp() {
    let pcm = render(
        "#synth va\n\
A @1 %cutoff=30 %mod1_src=5 %mod1_dst=1 %mod1_amt=200 o3 l4 v15 c v4 c\n\
B @1 %mod1_src=6 %mod1_dst=2 %mod1_amt=0 o4 l4 c o6 c\n\
C @1 %mod1_src=7 %mod1_dst=1 %mod1_amt=170 %cutoff=40 o4 l8 [c e g e]4\n",
    );
    assert!(all_finite(&pcm) && rms(&pcm, 0.0, 2.0) > 0.0);
    let ramp = render(
        "#synth va\nA t120 @1 %mod1_src=5 %mod1_dst=2 %mod1_amt=100 %mod1_amt=200,1 o4 l1 v15 c",
    );
    assert!(all_finite(&ramp));
}
