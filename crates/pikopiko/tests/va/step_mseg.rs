//! `va` のステップ変調（スロットのソース 11、`step_*`・`stp1`〜`stp16`）と多段エンベロープ（ソース 12、`mseg_*`）。
//! 使わなければ音が変わらないこと、拍に合って動くこと、形どおりに効くことを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn rms(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let s = &pcm[a..b.max(a)];
    if s.is_empty() {
        return 0.0;
    }
    (s.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>() / (2 * s.len()) as f32).sqrt()
}

fn max_diff(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x[0] - y[0]).abs().max((x[1] - y[1]).abs()))
        .fold(0.0, f32::max)
}

/// 120BPM で 1 つ 16 分音符 4 個（= 0.5 秒）の 4 ステップ [100, 0, 100, 0] を音量へ向ける（トランスゲート）。
const GATE: &str =
    "#synth va\nA t120 @1 %attack=0 %release=1 %step_n=4 %step_rate=4 %stp1=100 %stp3=100 \
    %mod1_src=11 %mod1_dst=2 %mod1_amt=0 o3 c1 c1";

/// スロットのソースに選ばなければ、ステップ・多段エンベロープの値を変えても音は変わらない。
#[test]
fn unused_sources_do_not_change_the_sound() {
    let plain = render("#synth va\nA t120 @1 %cutoff=60 o3 c1");
    let set = render(
        "#synth va\nA t120 @1 %cutoff=60 %step_n=4 %stp1=100 %stp2=30 %mseg_l1=80 %mseg_t1=50 %mseg_loop=1 o3 c1",
    );
    assert_eq!(max_diff(&plain, &set), 0.0);
}

#[test]
fn out_of_range_values_are_rejected() {
    for bad in [
        "%step_n=0",
        "%step_n=17",
        "%step_rate=17",
        "%stp1=101",
        "%mseg_t1=256",
        "%mseg_loop=2",
    ] {
        let (_, diags) = pikopiko::synth::compile(&format!("#synth va\nA @1 {bad} o4 c"));
        assert!(!diags.is_empty(), "{bad}");
    }
}

/// ステップ [100, 0, 100, 0] を音量のスロット（深さ -100%、ソース 1 で無音）へ向けると、
/// 値が 100 のステップの間は無音、0 のステップの間は鳴る（拍に合ったゲート）。
#[test]
fn step_gates_the_volume_on_the_beat() {
    // amt 0 は深さ -100%（スロットの 0〜200、100 が 0）：ステップが 1 のとき音量が 0
    let pcm = render(GATE);
    let on = rms(&pcm, 0.6, 0.9); // ステップ 2（値 0）：鳴る
    let off = rms(&pcm, 0.1, 0.4); // ステップ 1（値 100）：無音
    assert!(on > 0.01, "{on}");
    assert!(off < on * 0.05, "{off} {on}");
    let off2 = rms(&pcm, 1.1, 1.4); // ステップ 3
    let on2 = rms(&pcm, 1.6, 1.9); // ステップ 4
    assert!(off2 < on2 * 0.05 && on2 > 0.01);
}

/// ポリフォニックでもステップは効く。
#[test]
fn step_works_when_polyphonic() {
    let pcm = render(&GATE.replace("@1", "@1 %poly=1"));
    assert!(rms(&pcm, 0.6, 0.9) > 0.01);
    assert!(rms(&pcm, 0.1, 0.4) < rms(&pcm, 0.6, 0.9) * 0.05);
}

/// 多段エンベロープ：音量へ向けた形のとおり、0 → 山 → 0 と動く。
#[test]
fn mseg_shapes_the_volume() {
    let src = "#synth va\nA t120 @1 %attack=0 %release=1 %mseg_l1=100 %mseg_t1=30 %mseg_l2=100 %mseg_t2=0 \
        %mseg_l3=0 %mseg_t3=30 %mseg_l4=0 %mseg_t4=0 %mod1_src=12 %mod1_dst=2 %mod1_amt=200 o3 c1";
    let pcm = render(src);
    // 音量に（1 + 値）を掛ける設定なので、値が 0 のとき元の音量、1 のとき 2 倍
    let start = rms(&pcm, 0.0, 0.03);
    let peak = rms(&pcm, 0.3, 0.33);
    let end = rms(&pcm, 0.8, 1.0);
    assert!(peak > start * 1.3, "{start} {peak}");
    assert!(end < peak * 0.7, "{end} {peak}");
}

/// `step_key` が 1 なら、新しい音の頭でステップが 1 つ目に戻る。0 なら曲の時間のまま回り続ける。
#[test]
fn step_key_restarts_the_steps_on_each_note() {
    // 0.5 秒休んでから鳴らす：曲の時間では 2 つ目（値 0 = 鳴る）、戻すと 1 つ目（値 100 = 無音）
    let free = render(&GATE.replace("o3 c1 c1", "r4 o3 c2"));
    let keyed = render(
        &GATE
            .replace("o3 c1 c1", "r4 o3 c2")
            .replace("%step_n=4", "%step_key=1 %step_n=4"),
    );
    assert!(rms(&free, 0.6, 0.9) > 0.01);
    assert!(rms(&keyed, 0.6, 0.9) < rms(&free, 0.6, 0.9) * 0.05);
    // 0 を書いても書かなくても同じ
    let zero = render(
        &GATE
            .replace("o3 c1 c1", "r4 o3 c2")
            .replace("%step_n=4", "%step_key=0 %step_n=4"),
    );
    assert_eq!(max_diff(&free, &zero), 0.0);
}

/// ポリフォニックでも多段エンベロープが効く（今までは 0 で、音量の形が付かなかった）。
#[test]
fn mseg_is_per_note_with_polyphony() {
    let src = |tail: &str| {
        format!(
            "#synth va\nA t120 @1 %poly=1 %attack=0 %release=1 %mseg_l1=100 %mseg_t1=30 %mseg_l2=100 %mseg_t2=0 \
             %mseg_l3=0 %mseg_t3=30 %mseg_l4=0 %mseg_t4=0 %mod1_src=12 %mod1_dst=2 %mod1_amt=200 {tail}"
        )
    };
    // 1 音だけでも、単音と同じように 0 → 山 → 0 と動く
    let one = render(&src("o3 c1"));
    assert!(rms(&one, 0.3, 0.33) > rms(&one, 0.0, 0.03) * 1.3);
    assert!(rms(&one, 0.8, 1.0) < rms(&one, 0.3, 0.33) * 0.7);
    // 和音でも、どの音も自分の頭から山を作る（全体で 1 つを共有すると、音ごとの遅れで形が崩れる）
    let chord = render(&src("o3 'c e g'1"));
    assert!(rms(&chord, 0.3, 0.33) > rms(&chord, 0.0, 0.03) * 1.3);
    assert!(rms(&chord, 0.8, 1.0) < rms(&chord, 0.3, 0.33) * 0.7);
}
