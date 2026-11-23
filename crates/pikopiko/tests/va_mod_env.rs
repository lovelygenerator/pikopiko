//! `va` のモジュレーション用のエンベロープ：フィルターのエンベロープの立ち上がり・保持・余韻
//! （`fattack`・`fsustain`・`frelease`）と、汎用のエンベロープ（`menv1_*`・`menv2_*`、スロットのソース 9・10）。
//! 既定値では音が変わらないこと、それぞれが期待どおりの形で効くことを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn range(pcm: &[[f32; 2]], from: f32, to: f32) -> &[[f32; 2]] {
    let a = ((from * SR as f32) as usize).min(pcm.len());
    let b = ((to * SR as f32) as usize).min(pcm.len());
    &pcm[a..b.max(a)]
}

/// 区間の音量（RMS）。
fn rms(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let s = range(pcm, from, to);
    if s.is_empty() {
        return 0.0;
    }
    let sum: f32 = s.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum();
    (sum / (2 * s.len()) as f32).sqrt()
}

/// 区間の明るさ：隣どうしの差の RMS を音量で割ったもの（高域が多いほど大きい。音量には左右されない）。
fn brightness(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let s = range(pcm, from, to);
    let diff: f32 = s
        .windows(2)
        .map(|w| {
            let l = w[1][0] - w[0][0];
            let r = w[1][1] - w[0][1];
            l * l + r * r
        })
        .sum();
    let d = (diff / (2 * s.len().max(2)) as f32).sqrt();
    d / rms(pcm, from, to).max(1e-9)
}

fn max_diff(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x[0] - y[0]).abs().max((x[1] - y[1]).abs()))
        .fold(0.0, f32::max)
}

const PAD: &str = "#synth va\nA t120 @0 %cutoff=20 %fenv=90 %fdecay=40 %release=150";

/// 新しいパラメータを既定値で書いても、書かない曲と 1 サンプルも変わらない。
/// 汎用のエンベロープは、スロットのソースに選ばなければ値を変えても音は変わらない。
#[test]
fn defaults_and_unused_envelopes_do_not_change_the_sound() {
    let plain = render(&format!("{PAD} o4 c2 r2 'c e g'2"));
    let zeros = render(&format!(
        "{PAD} %fattack=0 %fsustain=0 %frelease=0 %menv1_attack=0 %menv1_decay=30 \
         %menv1_sustain=0 %menv1_release=10 o4 c2 r2 'c e g'2"
    ));
    assert_eq!(max_diff(&plain, &zeros), 0.0);
    let unused = render(&format!(
        "{PAD} %menv1_attack=50 %menv1_sustain=80 %menv2_decay=5 o4 c2 r2 'c e g'2"
    ));
    assert_eq!(max_diff(&plain, &unused), 0.0);
}

/// `fattack` を上げると、出だしのフィルターの開きが遅れる（出だしが暗い）。
#[test]
fn filter_attack_delays_the_opening() {
    let fast = render(&format!("{PAD} o4 c1"));
    let slow = render(&format!("{PAD} %fattack=50 o4 c1"));
    let b_fast = brightness(&fast, 0.0, 0.04);
    let b_slow = brightness(&slow, 0.0, 0.04);
    assert!(b_slow < b_fast * 0.8, "{b_slow} / {b_fast}");
}

/// `fsustain` で、伸ばした音のフィルターが開いたまま保たれる。
#[test]
fn filter_sustain_keeps_it_open() {
    let closed = render(&format!("{PAD} o4 c1"));
    let held = render(&format!("{PAD} %fsustain=70 o4 c1"));
    let b_closed = brightness(&closed, 1.2, 1.8);
    let b_held = brightness(&held, 1.2, 1.8);
    assert!(b_held > b_closed * 1.3, "{b_held} / {b_closed}");
}

/// `frelease` を入れると、離したあとにフィルターが閉じる。0 なら `fdecay` のまま（保持に向かって）続く。
#[test]
fn filter_release_closes_after_note_off() {
    // 0.5 秒鳴らして離し、余韻（release 1.5 秒）の間の明るさを比べる
    let keep = render(&format!("{PAD} %fsustain=100 o4 c4 r1"));
    let close = render(&format!("{PAD} %fsustain=100 %frelease=10 o4 c4 r1"));
    // 鳴らしている間は同じ
    assert_eq!(
        max_diff(range(&keep, 0.0, 0.45), range(&close, 0.0, 0.45)),
        0.0
    );
    let b_keep = brightness(&keep, 0.7, 1.0);
    let b_close = brightness(&close, 0.7, 1.0);
    assert!(b_close < b_keep * 0.8, "{b_close} / {b_keep}");
}

/// 汎用のエンベロープをスロットで `cutoff` に向けると、立ち上がりと減衰の形どおりに開閉する。
#[test]
fn general_envelope_drives_a_slot() {
    let base = "#synth va\nA t120 @0 %cutoff=20 %release=50";
    let plain = render(&format!("{base} o4 c1"));
    // 立ち上がり 0.3 秒・保持 0 → 0.3 秒あたりが一番明るく、出だしと後半は暗い
    let env = render(&format!(
        "{base} %menv1_attack=30 %menv1_decay=20 %mod1_src=9 %mod1_dst=1 %mod1_amt=200 o4 c1"
    ));
    assert!(max_diff(&plain, &env) > 1e-3);
    let start = brightness(&env, 0.0, 0.03);
    let peak = brightness(&env, 0.27, 0.33);
    let late = brightness(&env, 1.5, 1.8);
    assert!(
        peak > start * 1.3 && peak > late * 1.3,
        "{start} {peak} {late}"
    );
    // 2 本目も同じように使える
    let env2 = render(&format!(
        "{base} %menv2_attack=30 %menv2_decay=20 %mod2_src=10 %mod2_dst=1 %mod2_amt=200 o4 c1"
    ));
    assert_eq!(max_diff(&env, &env2), 0.0);
}

/// 新しい音のたびに頭から始め、つないだ音（`&`）では始め直さない。
#[test]
fn general_envelope_restarts_per_note_but_not_on_tie() {
    let base = "#synth va\nA t120 @0 %cutoff=20 %release=5 %menv1_decay=10 %mod1_src=9 %mod1_dst=1 %mod1_amt=200";
    let two = render(&format!("{base} o4 c2 c2"));
    let tied = render(&format!("{base} o4 c2&c2"));
    let b_two = brightness(&two, 1.0, 1.05);
    let b_tied = brightness(&tied, 1.0, 1.05);
    assert!(b_two > b_tied * 1.3, "{b_two} / {b_tied}");
}

/// ポリフォニックでは汎用のエンベロープは 0（スロットに選んでも音は変わらない）。
/// フィルターのエンベロープの立ち上がりは音ごとに効く。
#[test]
fn polyphonic() {
    let base = "#synth va\nA t120 @0 %poly=1 %cutoff=20 %fenv=90 %fdecay=40";
    let plain = render(&format!("{base} 'c e g'1"));
    let menv = render(&format!(
        "{base} %menv1_attack=30 %mod1_src=9 %mod1_dst=1 %mod1_amt=200 'c e g'1"
    ));
    assert_eq!(max_diff(&plain, &menv), 0.0);
    let slow = render(&format!("{base} %fattack=50 'c e g'1"));
    let b_plain = brightness(&plain, 0.0, 0.04);
    let b_slow = brightness(&slow, 0.0, 0.04);
    assert!(b_slow < b_plain * 0.8, "{b_slow} / {b_plain}");
}

/// 範囲外の値は診断で弾く。
#[test]
fn out_of_range_values_are_rejected() {
    for bad in [
        "%fattack=256",
        "%fsustain=101",
        "%frelease=256",
        "%menv1_decay=0",
        "%menv2_release=0",
        "%menv1_sustain=101",
    ] {
        let (_, diags) = pikopiko::synth::compile(&format!("#synth va\nA @1 {bad} o4 c"));
        assert!(!diags.is_empty(), "{bad} が通った");
    }
}
