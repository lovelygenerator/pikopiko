//! `va` のスーパーソウの音作り：センターとサイドの音量（`uni_blend`）、デチューン配分の曲線（`uni_curve`）、
//! 声ごとのドリフト（`uni_drift`）、ハイパスの音程追従（`hpf_key`）、発音時の位相（`phase_mode`）。
//! 既定値では音が変わらないこと、それぞれが期待どおりの向きで効くこと、同じ曲は毎回同じ音になることを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn rms(pcm: &[[f32; 2]]) -> f32 {
    let sum: f32 = pcm.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum();
    (sum / (2 * pcm.len().max(1)) as f32).sqrt()
}

fn max_diff(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x[0] - y[0]).abs().max((x[1] - y[1]).abs()))
        .fold(0.0, f32::max)
}

const BASE: &str = "#synth va\nA t120 @1 %voices=7 %detune=40";

fn held(extra: &str) -> Vec<[f32; 2]> {
    render(&format!("{BASE} {extra} o4 l1 v15 c"))
}

/// 新しいパラメータを既定値で書いても、書かない曲と 1 サンプルも変わらない。
#[test]
fn defaults_do_not_change_the_sound() {
    let plain = held("");
    let zeros = held("%uni_blend=50 %uni_curve=50 %uni_drift=0 %hpf_key=0 %phase_mode=0");
    assert_eq!(max_diff(&plain, &zeros), 0.0);
}

/// 範囲の外の値は診断になる。
#[test]
fn out_of_range_values_are_rejected() {
    for bad in [
        "%uni_blend=101",
        "%uni_curve=101",
        "%uni_drift=101",
        "%hpf_key=101",
        "%phase_mode=3",
    ] {
        let (_, diags) = pikopiko::synth::compile(&format!("{BASE} {bad} o4 c"));
        assert!(!diags.is_empty(), "{bad}");
    }
}

/// 中央の声の割合：全体の大きさはほぼそのまま（±2dB）で、中央の声の割合だけが変わる（広がりが変わる）。
/// 声の数が偶数・奇数・1 でも割れない。
#[test]
fn blend_moves_the_centre_voice_but_keeps_the_level() {
    let mid = held("");
    for blend in [0, 100] {
        let pcm = held(&format!("%uni_blend={blend}"));
        let ratio = rms(&pcm) / rms(&mid);
        assert!((0.8..1.26).contains(&ratio), "blend {blend}: {ratio}");
        assert!(max_diff(&mid, &pcm) > 1e-3, "blend {blend}");
    }
    // 中央の声が消えるほど、左右の違いが大きい
    let side = |pcm: &[[f32; 2]]| pcm.iter().map(|f| (f[0] - f[1]).abs()).sum::<f32>();
    assert!(side(&held("%uni_blend=0")) > side(&held("%uni_blend=100")));
    for n in [1, 2, 6, 7, 15] {
        let pcm = held(&format!("%voices={n} %uni_blend=100 %uni_curve=100"));
        assert!(pcm
            .iter()
            .flatten()
            .all(|x| x.is_finite() && x.abs() <= 1.0));
    }
}

/// デチューン配分の曲線：音が変わり、割れず、左右に広がったまま。
#[test]
fn curve_changes_the_spread_and_stays_stable() {
    let plain = held("");
    for curve in [0, 100] {
        let c = held(&format!("%uni_curve={curve}"));
        assert!(max_diff(&plain, &c) > 1e-3, "{curve}");
        assert!(c.iter().flatten().all(|x| x.is_finite() && x.abs() <= 1.0));
        let side: f32 = c.iter().map(|f| (f[0] - f[1]).abs()).sum();
        assert!(side > 1.0, "{curve}");
    }
}

/// ドリフト：伸ばした音が時間とともに変わり、同じ曲は毎回同じ音になる（状態を持たない）。
#[test]
fn drift_moves_over_time_and_is_deterministic() {
    let still = held("");
    let drift = held("%uni_drift=100");
    assert!(max_diff(&still, &drift) > 1e-3);
    assert_eq!(max_diff(&drift, &held("%uni_drift=100")), 0.0);
    // 始めの 0.05 秒はほぼ同じ（揺れは遅い）
    let n = SR as usize / 20;
    let early = max_diff(&still[..n], &drift[..n]);
    let late = max_diff(&still[SR as usize..], &drift[SR as usize..]);
    assert!(late > early, "{early} {late}");
}

/// ハイパスの音程追従：低い音では固定より下がって基音を残し、高い音では上がって削る。
#[test]
fn hpf_key_follows_the_pitch() {
    let low = |k: u32| rms(&render(&format!("{BASE} %hpf=60 %hpf_key={k} o2 l1 v15 c")));
    let high = |k: u32| rms(&render(&format!("{BASE} %hpf=60 %hpf_key={k} o6 l1 v15 c")));
    assert!(low(100) > low(0), "{} {}", low(100), low(0));
    assert!(high(100) < high(0), "{} {}", high(100), high(0));
}

/// 同じ音を休みをはさんで 2 回鳴らしたとき、1 音目と 2 音目の頭 `n` サンプルの差。
fn retrigger_diff(extra: &str) -> f32 {
    // 120BPM の 4 分音符 = 0.5 秒。休みで無音に戻してから 2 音目を鳴らす
    let pcm = render(&format!("{BASE} %release=1 {extra} o4 l4 v15 c r c"));
    let n = 2_000;
    let second = SR as usize; // 2 音目は 1.0 秒後
    max_diff(&pcm[..n], &pcm[second..second + n])
}

/// 発音時の位相：0 は毎回同じ頭、1 と 2 は音ごとに違う頭になる。どれも同じ曲は毎回同じ音。
#[test]
fn phase_mode_changes_the_start_of_each_note() {
    assert!(retrigger_diff("%phase_mode=0") < 1e-4);
    assert!(retrigger_diff("%phase_mode=1") > 1e-2);
    assert!(retrigger_diff("%phase_mode=2") > 1e-2);
    for mode in [1, 2] {
        let a = held(&format!("%phase_mode={mode}"));
        let b = held(&format!("%phase_mode={mode}"));
        assert_eq!(max_diff(&a, &b), 0.0, "mode {mode}");
        assert!(max_diff(&a, &held("")) > 1e-3, "mode {mode}");
        assert!(a.iter().flatten().all(|x| x.is_finite() && x.abs() <= 1.0));
    }
}

/// ポリフォニックと和音でも、新しいパラメータが効いて割れない。
#[test]
fn works_with_poly_and_chords() {
    let extra = "%uni_blend=70 %uni_curve=70 %uni_drift=50 %hpf=40 %hpf_key=100 %phase_mode=2";
    for poly in [0, 1] {
        let plain = render(&format!("{BASE} %poly={poly} o4 l2 'c e g' r"));
        let pcm = render(&format!("{BASE} %poly={poly} {extra} o4 l2 'c e g' r"));
        assert!(max_diff(&plain, &pcm) > 1e-3, "poly {poly}");
        assert!(pcm
            .iter()
            .flatten()
            .all(|x| x.is_finite() && x.abs() <= 1.0));
    }
}

/// 聴き比べのファイル（`songs/va/supersaw_quality/`）はどれも診断なしで鳴り、5 秒以下の 1 トラックで、音が出る。
#[test]
fn audition_files_compile_and_stay_short() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("songs/va/supersaw_quality");
    let mut count = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "mml") {
            continue;
        }
        let src = std::fs::read_to_string(&path).unwrap();
        let pcm = render(&src);
        let secs = pcm.len() as f32 / SR as f32;
        assert!(secs <= 5.0, "{}: {secs}s", path.display());
        assert!(rms(&pcm) > 0.001, "{}", path.display());
        count += 1;
    }
    assert_eq!(count, 14);
}
