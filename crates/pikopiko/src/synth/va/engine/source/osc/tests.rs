//! 2 つ目の発振器とノイズの層の単体テスト。

use super::*;

fn defaults() -> [u32; param::COUNT] {
    let mut p = [0u32; param::COUNT];
    for (v, info) in p.iter_mut().zip(PARAMS.iter()) {
        *v = info.default;
    }
    p
}

fn run(params: &[u32; param::COUNT], dt: f32, n: usize, carrier: f32) -> Vec<(f32, f32)> {
    let mut st = Osc2::NEW;
    (0..n)
        .map(|_| {
            layer(
                tone::SAW,
                ParamView::of::<Osc2Layer>(params),
                &mut st,
                dt,
                &Mods::NONE,
                carrier,
            )
        })
        .collect()
}

fn base() -> [u32; param::COUNT] {
    let mut p = defaults();
    p[param::OSC2 as usize] = 1; // 鋸歯状波
    p[param::OSC2_MIX as usize] = 100;
    p
}

/// 既定値（1 声・シンクなし・リングなし）は、以前の 1 つの発振器の計算（鋸歯状波を `osc2_mix` で掛ける）と
/// ビット単位で同じ値を左右同じに返す。
#[test]
fn defaults_are_the_old_single_oscillator() {
    let p = base();
    let dt = 0.013f32;
    let mut phase = 0.0f32;
    let dt2 = (dt * m::exp2(0.0)).min(0.49);
    for (i, (l, r)) in run(&p, dt, 500, 0.7).into_iter().enumerate() {
        let old = dsp::saw(phase, dt2) * 100.0 / 100.0;
        dsp::advance(&mut phase, dt2);
        assert_eq!(l.to_bits(), old.to_bits(), "{i}");
        assert_eq!(r.to_bits(), old.to_bits(), "{i}");
    }
}

/// リング 100%：1 つ目の発振器の値が 0 なら 0、1 なら（スーパーソウ以外は）掛けないときと同じ。
#[test]
fn ring_multiplies_by_the_carrier() {
    let mut p = base();
    let plain = run(&p, 0.02, 200, 1.0);
    p[usize::from(param::RING)] = 100;
    let silent = run(&p, 0.02, 200, 0.0);
    let unity = run(&p, 0.02, 200, 1.0);
    let half = run(&p, 0.02, 200, 0.5);
    for i in 0..200 {
        assert_eq!(silent[i], (0.0, 0.0));
        assert_eq!(unity[i], plain[i]);
        assert!((half[i].0 - plain[i].0 * 0.5).abs() < 1e-6);
    }
}

/// ユニゾンは声の数が変わっても音量（RMS）がそろい、`width` が 0 なら左右は同じ。
#[test]
fn unison_keeps_the_level_and_width_controls_stereo() {
    let rms = |v: &[(f32, f32)]| {
        let s: f32 = v.iter().map(|(l, r)| (l * l + r * r) * 0.5).sum();
        (s / v.len() as f32).sqrt()
    };
    let mut p = base();
    let one = rms(&run(&p, 0.01, 20_000, 0.0));
    for n in [2u32, 3, 5, 7] {
        p[usize::from(param::OSC2_VOICES)] = n;
        let r = rms(&run(&p, 0.01, 20_000, 0.0));
        assert!((r / one - 1.0).abs() < 0.25, "{n}: {r} / {one}");
    }
    p[usize::from(param::OSC2_VOICES)] = 5;
    p[param::WIDTH as usize] = 0;
    assert!(run(&p, 0.01, 2_000, 0.0).iter().all(|(l, r)| l == r));
    // width 100：どの声の数でも左右の音量が釣り合う（偏らない）
    p[param::WIDTH as usize] = 100;
    for n in 2..=7u32 {
        p[usize::from(param::OSC2_VOICES)] = n;
        let out = run(&p, 0.01, 20_000, 0.0);
        assert!(out.iter().any(|(l, r)| l != r), "{n}");
        let (l, r): (f32, f32) = out
            .iter()
            .fold((0.0, 0.0), |a, (l, r)| (a.0 + l * l, a.1 + r * r));
        assert!((l / r - 1.0).abs() < 0.3, "{n}: {l} / {r}");
    }
}

/// ハードシンク：音は有限で収まり、位相を戻す段差が PolyBLEP でならされている
/// （隣り合うサンプルの差が、ならさない段差の大きさ（約 1.8）より十分小さい）。
/// 2 つ目の発振器の周期は、基準（1 つ目の発振器）の周期にそろう。
#[test]
fn hard_sync_smooths_steps_and_locks_to_the_master_period() {
    let mut p = base();
    p[usize::from(param::SYNC)] = 1;
    p[usize::from(param::SYNC_PITCH)] = 11; // 基準より約 1.89 倍：位相が 0.9 付近で戻され、段差が大きい
                                            // 基準の周期がちょうど 50 サンプルになる高さ
    let out = run(&p, 0.02, 5_000, 0.0);
    assert!(out
        .iter()
        .all(|(l, r)| l.is_finite() && l.abs() < 2.0 && l == r));
    let max_jump = out
        .windows(2)
        .map(|w| (w[1].0 - w[0].0).abs())
        .fold(0.0f32, f32::max);
    assert!(max_jump < 1.5, "{max_jump}");
    // 50 サンプルごとに同じ波形になる（最初の周期は 1 サンプル遅れの立ち上がりを含むので 3 周期目以降）
    for i in 200..400 {
        assert!((out[i].0 - out[i + 50].0).abs() < 1e-3, "{i}");
    }
}

/// ノイズの層：量が 0 なら乱数を進めず 0。100 ならホワイトノイズ、`noise_tone` を下げると暗い（隣との差が小さい）。
#[test]
fn noise_layer_amount_and_tone() {
    let mut p = defaults();
    let mut noise = Noise::new(1);
    let mut lp = 0.0;
    assert_eq!(
        layer_noise(
            ParamView::of::<NoiseLayer>(&p),
            &mut noise,
            &mut lp,
            &Mods::NONE
        ),
        0.0
    );
    assert_eq!(noise.next(), Noise::new(1).next(), "乱数は進まない");
    let mut rough = |tone: u32| {
        p[usize::from(param::NOISE_AMT)] = 100;
        p[usize::from(param::NOISE_TONE)] = tone;
        let (mut noise, mut lp) = (Noise::new(7), 0.0);
        let v: Vec<f32> = (0..20_000)
            .map(|_| {
                layer_noise(
                    ParamView::of::<NoiseLayer>(&p),
                    &mut noise,
                    &mut lp,
                    &Mods::NONE,
                )
            })
            .collect();
        let d: f32 = v.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        let a: f32 = v.iter().map(|x| x.abs()).sum();
        d / a
    };
    let (a, b, c) = (rough(100), rough(50), rough(10));
    assert!(a > b * 1.5 && b > c * 1.5, "{a} {b} {c}");
}
