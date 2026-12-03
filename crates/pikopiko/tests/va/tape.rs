//! `va` のテープ風（`%tape`）・テープストップ（`%tstop`）・レコードのクラックル（`%mst_crk`）。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn mono(p: &[[f32; 2]]) -> Vec<f32> {
    p.iter().map(|f| f[0]).collect()
}

fn peak(p: &[f32]) -> f32 {
    p.iter().fold(0.0, |m, x| m.max(x.abs()))
}

/// 区間の中の零点通過の数から求めた周波数（Hz）。
fn freq(p: &[f32], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(p.len());
    let mut n = 0;
    for w in p[a..b].windows(2) {
        if w[0] <= 0.0 && w[1] > 0.0 {
            n += 1;
        }
    }
    n as f32 / (to - from)
}

const BASE: &str = "#synth va\nA t120 @0 %cutoff=127 o3 l1 v15 a1 a1";

#[test]
fn defaults_leave_the_sound_unchanged() {
    // 0 のパラメータを明示しても、何も書かないのと同じ音
    let plain = render(BASE);
    let zero = render(&BASE.replace("@0", "@0 %tape=0 %tstop=0 %mst_crk=0"));
    assert_eq!(plain, zero);
}

#[test]
fn tape_changes_the_sound_and_stays_finite() {
    let plain = mono(&render(BASE));
    let tape = mono(&render(&BASE.replace("@0", "@0 %tape=60")));
    assert_ne!(plain, tape);
    assert!(tape.iter().all(|x| x.is_finite()));
    assert!(peak(&tape) > 0.05 && peak(&tape) < 2.0);
}

#[test]
fn tape_wobbles_the_pitch_and_wow_scale_zero_removes_it() {
    // ワウは 0.6Hz。短い区間ごとの周波数のばらつきが、倍率 0 では小さくなる
    let spread = |extra: &str| {
        let p = mono(&render(&BASE.replace("@0", &format!("@0 {extra}"))));
        let fs: Vec<f32> = (0..6)
            .map(|i| freq(&p, 0.3 + i as f32 * 0.25, 0.55 + i as f32 * 0.25))
            .collect();
        fs.iter().cloned().fold(f32::MIN, f32::max) - fs.iter().cloned().fold(f32::MAX, f32::min)
    };
    let wobble = spread("%tape=100 %tape_flutter=0 %tape_sat=0 %tape_tone=0");
    let still = spread("%tape=100 %tape_wow=0 %tape_flutter=0 %tape_sat=0 %tape_tone=0");
    assert!(wobble > still + 2.0, "wobble {wobble} still {still}");
}

#[test]
fn tape_scales_are_independent() {
    let a = render(&BASE.replace("@0", "@0 %tape=50 %tape_tone=0"));
    let b = render(&BASE.replace("@0", "@0 %tape=50 %tape_tone=200"));
    assert_ne!(a, b);
}

#[test]
fn tstop_slows_and_stops_the_sound() {
    // 2 秒目から 1 秒で止まる：止まる途中で周波数が下がり、最後は無音
    let src = "#synth va\nA t120 @0 %cutoff=127 o3 l1 v15 a1 %tstop=100,2 a1 a1";
    let p = mono(&render(src));
    let before = freq(&p, 0.5, 1.5);
    assert!(before > 200.0 && before < 240.0, "before {before}");
    let during = freq(&p, 2.2, 2.7);
    assert!(during < before * 0.9, "during {during} before {before}");
    let end = &p[(5.5 * SR as f32) as usize..(5.9 * SR as f32) as usize];
    assert!(peak(end) < 0.01, "stopped tape is silent");
}

#[test]
fn tstop_returning_to_zero_runs_back_to_the_original() {
    let src = "#synth va\nA t120 @0 %cutoff=127 o3 l1 v15 a1 %tstop=100,1 a1 %tstop=0 a1 a1 a1";
    let p = mono(&render(src));
    assert!(p.iter().all(|x| x.is_finite()));
    // 戻したあと（5 秒以降）は元と同じ周波数
    let back = freq(&p, 6.0, 7.0);
    assert!(back > 200.0 && back < 240.0, "back {back}");
}

#[test]
fn crackle_adds_sparse_pops_into_silence() {
    // 無音のトラックでも粒が出る。粒の数は多さに比例して増える
    let pops = |crk: u32| {
        let src = format!("#synth va\nA t120 @0 %mst_crk={crk} o3 l1 v0 r1 r1 r1 r1");
        let p = mono(&render(&src));
        let mut n = 0;
        let mut quiet = 0;
        for x in &p {
            if x.abs() > 0.02 && quiet > 480 {
                n += 1;
                quiet = 0;
            }
            if x.abs() <= 0.02 {
                quiet += 1;
            }
        }
        n
    };
    let none = pops(0);
    let few = pops(30);
    let many = pops(100);
    assert_eq!(none, 0);
    assert!(few > 0 && many > few * 2, "few {few} many {many}");
}

#[test]
fn crackle_is_deterministic() {
    let src = "#synth va\nA t120 @0 %mst_crk=60 %mst_crk_big=40 o3 l4 c e g c";
    assert_eq!(render(src), render(src));
}
