//! グラニュラーの単体テスト（`va` の曲で確かめる）。

use super::*;
use crate::synth::va::VA;

fn defaults() -> Vec<u32> {
    VA.params.iter().map(|p| p.default).collect()
}

const SR: f32 = 48_000.0;

fn run(g: &mut GranularFx, p: &Params<'_>, x: f32) -> Option<[f32; 2]> {
    g.update(p, SR).then(|| g.process([x, x], SR))
}

fn shaped(d: &[u32]) -> GranularFx {
    let mut g = GranularFx::new(48_000);
    g.update(&Params::new(d), SR);
    g
}

/// 粒の音の大きさ（RMS）。440Hz のサイン波を 1 秒録りながら鳴らし、後半の 0.5 秒で測る
/// （読む位置のばらつきは既定のまま。粒どうしの位相がばらけて、重なりが力の和になる）。
fn wet_rms(set: &[(u8, u32)]) -> f32 {
    let mut d = defaults();
    d[usize::from(param::GRAIN)] = 100;
    for &(id, v) in set {
        d[usize::from(id)] = v;
    }
    let p = Params::new(&d);
    let mut g = GranularFx::new(48_000);
    let mut sum = 0.0f64;
    for i in 0..48_000 {
        let x = m::sin(core::f32::consts::TAU * 440.0 * i as f32 / SR) * 0.5;
        let y = run(&mut g, &p, x).unwrap();
        if i >= 24_000 {
            sum += f64::from(y[0] * y[0] + y[1] * y[1]) / 2.0;
        }
    }
    (sum / 24_000.0).sqrt() as f32
}

/// 粒の音量の形を変えても、粒の音全体の大きさは変わらない（形の力で割る）。
#[test]
fn envelope_shape_keeps_the_level() {
    let hann = wet_rms(&[(param::GR_COUNT, 8)]);
    for set in [
        [(param::GR_ATK, 0), (param::GR_DCY, 0)],
        [(param::GR_ATK, 5), (param::GR_DCY, 95)],
        [(param::GR_CURVE, 100), (param::GR_COUNT, 8)],
    ] {
        let mut all = vec![(param::GR_COUNT, 8)];
        all.extend_from_slice(&set);
        let r = wet_rms(&all);
        let db = 20.0 * (r / hann).log10();
        // 形の力で割らないと、形によって数 dB ずれる
        assert!(db.abs() < 1.0, "{set:?}: {db:.2} dB");
    }
}

/// 粒の始まりの端数：音の高さに合わせた刻みは、間隔の端数を捨てずに並ぶ（粒の間隔の平均が
/// 音の周期に一致する）。
#[test]
fn tracked_grains_keep_the_fractional_interval() {
    let mut d = defaults();
    d[usize::from(param::GRAIN)] = 100;
    d[usize::from(param::GR_TRACK)] = 1;
    let mut p = Params::new(&d);
    p.note_hz = 1234.5;
    let mut g = GranularFx::new(48_000);
    let mut starts = Vec::new();
    for i in 0..4_800 {
        run(&mut g, &p, 0.1);
        for gr in g.grains.iter().filter(|gr| gr.on && gr.age == 1) {
            starts.push(i as f64 - f64::from(gr.t0));
        }
    }
    let period = f64::from(SR) / 1234.5;
    let span = starts.last().unwrap() - starts[0];
    let mean = span / (starts.len() - 1) as f64;
    assert!((mean / period - 1.0).abs() < 1e-3, "{mean} / {period}");
    // 1 つずつの間隔も周期から 1/1000 サンプルの単位でしかずれない
    for w in starts.windows(2) {
        assert!(((w[1] - w[0]) - period).abs() < 1e-3, "{}", w[1] - w[0]);
    }
}

/// 左右を別に録る：左だけの音を入れ、粒を左右に散らさなければ（`gr_width` 0）、右には何も出ない。
#[test]
fn keeps_the_stereo_image() {
    let mut d = defaults();
    d[usize::from(param::GRAIN)] = 100;
    d[usize::from(param::GR_WIDTH)] = 0;
    let p = Params::new(&d);
    let mut g = GranularFx::new(48_000);
    let (mut l, mut r) = (0.0f32, 0.0f32);
    for i in 0..24_000 {
        let x = m::sin(core::f32::consts::TAU * 220.0 * i as f32 / SR) * 0.5;
        g.update(&p, SR);
        let y = g.process([x, 0.0], SR);
        l = l.max(y[0].abs());
        r = r.max(y[1].abs());
    }
    assert!(l > 0.1, "{l}");
    assert!(r < 1e-6, "{r}");
}

/// スケールに丸める：いちばん近い音階の音へ（オクターブをまたいでも）。0 は丸めない。
#[test]
fn quantize_rounds_to_the_nearest_scale_note() {
    assert_eq!(quantize(1.4, 0), 1.4);
    assert_eq!(quantize(1.4, 1), 1.0);
    assert_eq!(quantize(1.4, 2), 2.0);
    assert_eq!(quantize(-0.6, 2), -1.0);
    assert_eq!(quantize(5.6, 3), 5.0);
    assert_eq!(quantize(10.0, 4), 9.0);
    assert_eq!(quantize(11.0, 4), 12.0);
    assert_eq!(quantize(-13.2, 1), -13.0);
}

/// フィードバック：入力が止まった後も粒の音が長く残り、戻す量が最大でも発散しない。
#[test]
fn feedback_lengthens_the_tail_without_blowing_up() {
    let tail = |fb: u32| {
        let mut d = defaults();
        d[usize::from(param::GRAIN)] = 100;
        d[usize::from(param::GR_FB)] = fb;
        let p = Params::new(&d);
        let mut g = GranularFx::new(48_000);
        let (mut late, mut peak) = (0.0f64, 0.0f32);
        for i in 0..48_000 * 6 {
            let x = if i < 24_000 {
                m::sin(core::f32::consts::TAU * 330.0 * i as f32 / SR) * 0.8
            } else {
                0.0
            };
            let y = run(&mut g, &p, x).unwrap();
            peak = peak.max(y[0].abs()).max(y[1].abs());
            if i >= 48_000 * 2 {
                late += f64::from(y[0] * y[0]);
            }
        }
        (late, peak)
    };
    let (dry, _) = tail(0);
    let (wet, peak) = tail(95);
    assert!(wet > dry * 100.0 + 1e-6, "{wet} / {dry}");
    assert!(peak < 4.0, "{peak}");
}

/// 粒が足りないとき：いちばん古い粒を短く消して使い回すので、決めた数だけ粒が出続ける
/// （間引かれない）。同時に鳴る粒は、消えていく途中のものを除いて上限を超えない。
#[test]
fn full_grains_are_recycled_instead_of_dropped() {
    let mut d = defaults();
    d[usize::from(param::GRAIN)] = 100;
    d[usize::from(param::GR_SIZE)] = 500;
    d[usize::from(param::GR_DENSITY)] = 400;
    d[usize::from(param::GR_POS)] = 60;
    let p = Params::new(&d);
    let mut g = GranularFx::new(48_000);
    let mut started = 0;
    for i in 0..48_000 * 2 {
        run(&mut g, &p, if i % 100 < 50 { 0.3 } else { -0.3 });
        started += g.grains.iter().filter(|gr| gr.on && gr.age == 1).count();
        let live = g.grains.iter().filter(|gr| gr.on && gr.fade == 0).count();
        assert!(live <= MAX_GRAINS, "{live}");
    }
    // 2 秒で 400 × 2 = 800 粒ほど（使い回さないと、64 粒が 0.5 秒ごとにしか空かず 256 粒ほど）
    assert!(started > 700, "{started}");
}

#[test]
fn off_while_grain_is_zero() {
    let d = defaults();
    let mut g = GranularFx::new(48_000);
    assert_eq!(run(&mut g, &Params::new(&d), 0.5), None);
}

#[test]
fn default_envelope_is_the_hann_window() {
    let mut d = defaults();
    d[param::GRAIN as usize] = 100;
    let g = shaped(&d);
    for i in 0..=100 {
        let t = i as f32 / 100.0;
        assert!((g.envelope(&g.shape, t) - g.hann_at(t)).abs() < 1e-6, "{t}");
    }
}

#[test]
fn envelope_shapes_start_and_end_at_zero() {
    for (atk, dcy, curve) in [(50, 50, 0), (0, 30, 50), (10, 10, 100), (80, 80, 50)] {
        let mut d = defaults();
        d[param::GRAIN as usize] = 100;
        d[param::GR_ATK as usize] = atk;
        d[param::GR_DCY as usize] = dcy;
        d[param::GR_CURVE as usize] = curve;
        let g = shaped(&d);
        let e = |t| g.envelope(&g.shape, t);
        assert!(e(1.0).abs() < 1e-4, "{atk} {dcy} {curve}");
        if atk > 0 {
            assert!(e(0.0).abs() < 1e-4, "{atk} {dcy} {curve}");
        }
        assert!(e(0.5) > 0.5, "{atk} {dcy} {curve}");
    }
}

#[test]
fn spawn_modes_follow_their_priority() {
    // 音の高さに合わせると、粒の間隔は 1 周期（440Hz なら約 109 サンプル）
    let mut d = defaults();
    d[param::GR_TRACK as usize] = 1;
    d[param::GR_SYNC as usize] = 4;
    let p = Params::new(&d).with_grain_ctx(120.0, 440.0);
    assert!((GranularFx::interval(&p, SR) - 48_000.0 / 440.0).abs() < 1e-6);
    // 拍に合わせると 16 分音符 ÷ 値（t120 の 16 分音符は 0.125 秒）
    d[param::GR_TRACK as usize] = 0;
    d[param::GR_COUNT as usize] = 8;
    let interval = GranularFx::interval(&Params::new(&d), SR);
    assert!((interval - 48_000.0 * 0.125 / 4.0).abs() < 1e-6);
    // 重なる数で決めると、粒の長さ（既定 30ms）÷ 数
    d[param::GR_SYNC as usize] = 0;
    let interval = GranularFx::interval(&Params::new(&d), SR);
    assert!((interval - 48_000.0 * 0.030 / 8.0).abs() < 1e-6);
    // どれもなければ 1 秒あたりの数（最大 5000）
    d[param::GR_COUNT as usize] = 0;
    d[param::GR_DENSITY as usize] = 5000;
    let interval = GranularFx::interval(&Params::new(&d), SR);
    assert!((interval - 48_000.0 / 5000.0).abs() < 1e-6);
}

#[test]
fn chord_notes_follow_the_strum() {
    // メジャー（0・4・7）を 1 オクターブ（4 × 3 = 12 半音）まで：0 4 7 12
    let mut d = defaults();
    d[param::GRAIN as usize] = 100;
    d[param::GR_CHORD as usize] = 3;
    for (strum, want) in [
        (strum::UP, [0.0, 4.0, 7.0, 12.0, 0.0, 4.0]),
        (strum::DOWN, [12.0, 7.0, 4.0, 0.0, 12.0, 7.0]),
        (strum::UP_DOWN, [0.0, 4.0, 7.0, 12.0, 7.0, 4.0]),
    ] {
        d[param::GR_STRUM as usize] = strum;
        let mut g = shaped(&d);
        let s = g.shape;
        let got: Vec<f32> = (0..6).map(|_| g.chord_semis(&s)).collect();
        assert_eq!(got, want, "{strum}");
    }
    // ランダムでも、選ぶのはコードの音だけ
    d[param::GR_STRUM as usize] = strum::RANDOM;
    d[param::GR_CRANGE as usize] = 16;
    let mut g = shaped(&d);
    let s = g.shape;
    for _ in 0..200 {
        let semi = g.chord_semis(&s) as u32;
        assert!(semi <= 48 && [0, 4, 7].contains(&(semi % 12)), "{semi}");
    }
}

#[test]
fn reads_never_overtake_the_write_head() {
    // 高く（コードで 4 オクターブ上まで）・長い粒で、凍結しないとき：読む位置は書いた音の範囲に
    // とどまる（収まらない粒は作らない）
    let mut d = defaults();
    d[param::GRAIN as usize] = 100;
    d[param::GR_PITCH as usize] = 48;
    d[param::GR_JITTER as usize] = 100;
    d[param::GR_SIZE as usize] = 500;
    d[param::GR_POS as usize] = 0;
    d[param::GR_SPREAD as usize] = 100;
    d[param::GR_REV as usize] = 50;
    d[param::GR_CHORD as usize] = 11;
    d[param::GR_CRANGE as usize] = 16;
    d[param::GR_TJIT as usize] = 100;
    let p = Params::new(&d);
    let mut g = GranularFx::new(48_000);
    let n = g.buf.len() as f64;
    for i in 0..96_000 {
        run(&mut g, &p, 0.1 + (i % 7) as f32 * 0.01);
        for gr in g.grains.iter().filter(|gr| gr.on) {
            // 書く位置から後ろへ測った距離が 0 より大きく、バッファの長さより小さい
            let behind = (g.write as f64 - gr.pos).rem_euclid(n);
            assert!(behind >= 1.0 && behind <= n - 1.0, "{behind}");
        }
    }
}

#[test]
fn aligned_grains_start_a_whole_number_of_periods_back() {
    let mut d = defaults();
    d[param::GRAIN as usize] = 100;
    d[param::GR_ALIGN as usize] = 1;
    d[param::GR_SPREAD as usize] = 60;
    d[param::GR_POS as usize] = 30;
    let p = Params::new(&d).with_grain_ctx(120.0, 480.0);
    let mut g = GranularFx::new(48_000);
    let n = g.buf.len() as f64;
    let mut seen = 0;
    for _ in 0..20_000 {
        run(&mut g, &p, 0.3);
        for gr in g.grains.iter().filter(|gr| gr.on && gr.age == 1) {
            // 作ったばかりの粒（書いた後に作り、1 サンプル分だけ読み進めている）
            let behind = (g.write as f64 - gr.pos).rem_euclid(n) + 1.0;
            let k = behind / 100.0;
            assert!((k - k.round()).abs() < 1e-6, "{behind}");
            seen += 1;
        }
    }
    assert!(seen > 10);
}

#[test]
fn clear_returns_to_unused_state() {
    let mut d = defaults();
    d[param::GRAIN as usize] = 100;
    d[param::GR_SPREAD as usize] = 80;
    d[param::GR_REV as usize] = 30;
    d[param::GR_CHORD as usize] = 4;
    d[param::GR_STRUM as usize] = strum::UP;
    d[param::GR_LJIT as usize] = 50;
    d[param::GR_TJIT as usize] = 50;
    let p = Params::new(&d);
    let mut g = GranularFx::new(48_000);
    let run_all = |g: &mut GranularFx| {
        (0..20_000)
            .map(|i| run(g, &p, ((i % 50) as f32 / 25.0 - 1.0) * 0.3))
            .collect::<Vec<_>>()
    };
    let first = run_all(&mut g);
    g.clear();
    assert_eq!(run_all(&mut g), first);
}
