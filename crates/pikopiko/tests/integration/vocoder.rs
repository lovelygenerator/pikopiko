#![cfg(feature = "vocoder")]
//! ボコーダー（`pikopiko::vocoder`）の振る舞いの検査。外の部品に頼らず、`f32` の列だけで確かめる。

use pikopiko::vocoder::{Vocoder, VocoderConfig, VocoderError};
use std::f32::consts::PI;

const SR: f32 = 44_100.0;

fn sine(hz: f32, n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| (2.0 * PI * hz * i as f32 / SR).sin())
        .collect()
}

/// 鋸歯状波（倍音が多いキャリアの代わり）。
fn saw(hz: f32, n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| ((hz * i as f32 / SR) % 1.0) * 2.0 - 1.0)
        .collect()
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// ある周波数の成分の強さ（Goertzel）。
fn power_at(x: &[f32], hz: f32) -> f32 {
    let w = 2.0 * PI * hz / SR;
    let (mut re, mut im) = (0.0_f32, 0.0_f32);
    for (i, v) in x.iter().enumerate() {
        re += v * (w * i as f32).cos();
        im += v * (w * i as f32).sin();
    }
    (re * re + im * im).sqrt() / x.len() as f32
}

fn quiet_cfg() -> VocoderConfig {
    let mut c = VocoderConfig::new(SR);
    c.sibilance = 0.0;
    c
}

#[test]
fn silent_modulator_gives_silence() {
    let mut v = Vocoder::new(VocoderConfig::new(SR)).unwrap();
    let out = v.render(&vec![0.0; 4410], &saw(220.0, 4410));
    assert!(out.iter().all(|s| *s == 0.0));
}

#[test]
fn output_follows_modulator_on_off() {
    let n = 22_050;
    let mut m = sine(1000.0, n);
    // 後半は無音
    m[n / 2..].iter_mut().for_each(|s| *s = 0.0);
    let mut v = Vocoder::new(quiet_cfg()).unwrap();
    let out = v.render(&m, &saw(110.0, n));
    let on = rms(&out[2000..n / 2 - 500]);
    let off = rms(&out[n / 2 + 8000..]);
    assert!(on > 0.01, "on = {on}");
    assert!(off < on * 0.02, "off = {off}, on = {on}");
}

#[test]
fn spectrum_follows_modulator() {
    // モジュレーターが 1kHz のとき、キャリアの倍音のうち 1kHz 付近が 3kHz 付近より強く出る
    let n = 44_100;
    let m = sine(1000.0, n);
    let c = saw(100.0, n); // 100Hz の倍音が並ぶ
    let mut v = Vocoder::new(quiet_cfg()).unwrap();
    let out = v.render(&m, &c);
    let tail = &out[n / 2..];
    let near = power_at(tail, 1000.0);
    let far = power_at(tail, 3000.0);
    assert!(near > far * 5.0, "near = {near}, far = {far}");
}

#[test]
fn block_processing_equals_sample_processing() {
    let m = sine(300.0, 3000);
    let c = saw(150.0, 3000);
    let mut a = Vocoder::new(VocoderConfig::new(SR)).unwrap();
    let whole = a.render(&m, &c);
    let mut b = Vocoder::new(VocoderConfig::new(SR)).unwrap();
    let mut split = vec![0.0; 3000];
    for s in (0..3000).step_by(257) {
        let e = (s + 257).min(3000);
        let k = b.process(&m[s..e], &c[s..e], &mut split[s..e]);
        assert_eq!(k, e - s);
    }
    assert_eq!(whole, split);
}

#[test]
fn length_is_the_shorter_input_and_output_is_finite() {
    let mut v = Vocoder::new(VocoderConfig::new(SR)).unwrap();
    let out = v.render(&sine(500.0, 1000), &saw(100.0, 700));
    assert_eq!(out.len(), 700);
    assert!(out.iter().all(|s| s.is_finite()));
}

#[test]
fn reset_makes_runs_repeatable() {
    let m = sine(700.0, 4000);
    let c = saw(120.0, 4000);
    let mut v = Vocoder::new(VocoderConfig::new(SR)).unwrap();
    let first = v.render(&m, &c);
    v.reset();
    assert_eq!(first, v.render(&m, &c));
}

#[test]
fn dry_one_passes_modulator() {
    // dry = 1 は原音だけ（ボコーダーの音の大きさにそろえた原音）。形は原音と同じ
    let mut c = VocoderConfig::new(SR);
    c.dry = 1.0;
    let n = 22_050;
    let m = sine(440.0, n);
    let out = Vocoder::new(c).unwrap().render(&m, &saw(100.0, n));
    let tail = n / 2;
    let dot: f32 = out[tail..].iter().zip(&m[tail..]).map(|(a, b)| a * b).sum();
    let corr = dot / (rms(&out[tail..]) * rms(&m[tail..]) * (n - tail) as f32);
    assert!(corr > 0.999, "corr = {corr}");
}

/// 原音は、ボコーダーの音の大きさにそろえてから混ぜる。`gain` を小さくして
/// ボコーダーの音が原音より数十 dB 小さいときでも、dry = 1 の大きさは dry = 0 の大きさとほぼ同じになり、
/// dry = 0.5 で原音が勝ちすぎない。
#[test]
fn dry_is_level_matched_to_wet() {
    let n = 44_100;
    let m = sine(800.0, n);
    let c = saw(110.0, n);
    let render = |dry: f32| {
        let mut cfg = quiet_cfg();
        cfg.gain = 0.01;
        cfg.dry = dry;
        Vocoder::new(cfg).unwrap().render(&m, &c)
    };
    let tail = n / 2;
    let wet = rms(&render(0.0)[tail..]);
    // 前提：そろえないと原音のほうがずっと大きい
    assert!(wet < rms(&m) * 0.1, "wet = {wet}");
    let dry = rms(&render(1.0)[tail..]);
    assert!(wet > 0.0);
    assert!(
        (0.8..1.25).contains(&(dry / wet)),
        "dry = {dry}, wet = {wet}"
    );
    // 半々でも、原音（そろえる前は数十 dB 大きい）だけが聞こえる大きさにはならない
    let half = rms(&render(0.5)[tail..]);
    assert!(half < wet * 1.5, "half = {half}, wet = {wet}");
}

#[test]
fn dry_zero_does_not_change_wet() {
    // dry = 0 では音量合わせを通らない（入れる前と同じ出力）
    let n = 8000;
    let m = sine(500.0, n);
    let c = saw(130.0, n);
    let a = Vocoder::new(quiet_cfg()).unwrap().render(&m, &c);
    let mut cfg = quiet_cfg();
    cfg.dry = 0.0;
    let b = Vocoder::new(cfg).unwrap().render(&m, &c);
    assert_eq!(a, b);
    assert!(rms(&a) > 0.0);
}

#[test]
fn invalid_config_is_rejected() {
    let mut c = VocoderConfig::new(SR);
    c.bands = 1;
    assert_eq!(
        Vocoder::new(c).unwrap_err(),
        VocoderError::OutOfRange("bands")
    );
    let mut c = VocoderConfig::new(SR);
    c.freq_high = SR; // ナイキスト以上
    assert_eq!(
        Vocoder::new(c).unwrap_err(),
        VocoderError::OutOfRange("freq_high")
    );
    let mut c = VocoderConfig::new(SR);
    c.gain = f32::NAN;
    assert!(Vocoder::new(c).is_err());
    assert!(Vocoder::new(VocoderConfig::new(f32::NAN)).is_err());
}

#[test]
fn smoothing_and_taper_are_validated_and_taper_lowers_high_bands() {
    let mut c = VocoderConfig::new(SR);
    c.smooth_hz = 5.0;
    assert_eq!(
        Vocoder::new(c).unwrap_err(),
        VocoderError::OutOfRange("smooth_hz")
    );
    let mut c = VocoderConfig::new(SR);
    c.taper_hz = 50.0;
    assert_eq!(
        Vocoder::new(c).unwrap_err(),
        VocoderError::OutOfRange("taper_hz")
    );
    // 6kHz のモジュレーターで、taper を効かせると高域の出力が小さくなる
    let n = 22_050;
    let (m, car) = (sine(6000.0, n), saw(100.0, n));
    let plain = Vocoder::new(quiet_cfg()).unwrap().render(&m, &car);
    let mut c = quiet_cfg();
    c.taper_hz = 2000.0;
    let tapered = Vocoder::new(c).unwrap().render(&m, &car);
    assert!(rms(&tapered[n / 2..]) < rms(&plain[n / 2..]) * 0.6);
}

#[test]
fn sibilance_makes_its_own_noise_and_does_not_pass_voiced_highs() {
    // 低い声（200Hz）と高い成分（6kHz）の持続音。高域をそのまま通すと 6kHz の笛が出るが、
    // 子音の経路はノイズなので 6kHz の線は目立たない
    let n = 44_100;
    let m: Vec<f32> = sine(200.0, n)
        .iter()
        .zip(sine(6000.0, n))
        .map(|(a, b)| a * 0.5 + b * 0.3)
        .collect();
    let mut c = VocoderConfig::new(SR);
    c.sibilance = 1.0;
    let out = Vocoder::new(c).unwrap().render(&m, &vec![0.0; n]);
    let tail = &out[n / 2..];
    let tonal = power_at(tail, 6000.0) * 2.0 / rms(tail).max(1e-9);
    assert!(tonal < 0.3, "tonal = {tonal}");
}

#[test]
fn hiss_cutoff_follows_the_band_top() {
    // 帯域の上限が 3kHz のとき、5kHz 未満でも上限寄りの高域（3.5kHz）の子音でノイズが出る
    // （カットオフが 5kHz のままだと 3.5kHz の成分は子音として取り出されず、無音になる）
    let n = 22_050;
    let mut c = VocoderConfig::new(SR);
    c.freq_high = 3000.0;
    c.sibilance = 1.0;
    let out = Vocoder::new(c)
        .unwrap()
        .render(&sine(3500.0, n), &vec![0.0; n]);
    assert!(rms(&out[n / 2..]) > 0.01);
}

#[test]
fn defaults_have_no_sibilance_and_cute_preset_is_valid() {
    assert_eq!(VocoderConfig::new(SR).sibilance, 0.0);
    let c = VocoderConfig::cute_voice(SR);
    assert!(c.validate().is_ok());
    assert_eq!(c.sibilance, 0.0);
    assert_eq!(c.bands, 28);
    // 子音なしなら、高域だけのモジュレーターは無音のキャリアでは無音
    let out = Vocoder::new(c)
        .unwrap()
        .render(&sine(6000.0, 4410), &vec![0.0; 4410]);
    assert!(out.iter().all(|s| *s == 0.0));
}

/// 帯域の中の周波数を動かした正弦波（モジュレーターと、`formant` だけずらしたキャリア）の出力の大きさの、
/// いちばん大きい所といちばん小さい所の差（dB）。帯域の隙間や打ち消し合いがあると大きくなる。
fn ripple_db(cfg: &VocoderConfig) -> f32 {
    let n = 13_230; // 0.3 秒
    let r = (cfg.freq_high / cfg.freq_low).powf(1.0 / (cfg.bands as f32 - 1.0));
    let (lo, hi) = (cfg.freq_low * r.sqrt(), cfg.freq_high / r.sqrt());
    let levels: Vec<f32> = (0..48)
        .map(|k| {
            let hz = lo * (hi / lo).powf(k as f32 / 47.0);
            let m = sine(hz, n);
            let c = sine(hz * cfg.formant_ratio(), n);
            let out = Vocoder::new(cfg.clone()).unwrap().render(&m, &c);
            rms(&out[n / 2..])
        })
        .collect();
    let max = levels.iter().cloned().fold(0.0_f32, f32::max);
    let min = levels.iter().cloned().fold(f32::MAX, f32::min);
    20.0 * (max / min).log10()
}

#[test]
fn band_sum_is_flat_with_automatic_width() {
    // `cute_voice` は帯域の量をわざと傾ける（`taper_hz`・`emphasis`）ので、それを外して帯域の並びだけを見る
    let mut cute = VocoderConfig::cute_voice(SR);
    cute.taper_hz = 0.0;
    cute.emphasis = 0.0;
    let mut cases = vec![VocoderConfig::new(SR), cute];
    for bands in [8, 64] {
        let mut c = VocoderConfig::new(SR);
        c.bands = bands;
        cases.push(c);
    }
    for c in cases {
        let db = ripple_db(&c);
        assert!(db < 3.0, "bands = {}, ripple = {db:.2} dB", c.bands);
    }
}

#[test]
fn automatic_width_is_the_default_and_explicit_q_still_works() {
    assert_eq!(VocoderConfig::new(SR).q, 0.0);
    assert_eq!(VocoderConfig::cute_voice(SR).q, 0.0);
    let mut c = VocoderConfig::new(SR);
    c.q = 0.3;
    assert_eq!(Vocoder::new(c).unwrap_err(), VocoderError::OutOfRange("q"));
    // 細い Q を書くと帯域の間に隙間ができる（わざとロボットらしくする用）
    let mut c = VocoderConfig::new(SR);
    c.q = 12.0;
    assert!(ripple_db(&c) > 10.0);
}

/// 鋸歯状波のキャリア（高い帯域ほど弱い）で、モジュレーターの正弦波 `hz` を通した出力の実効値。
fn level_through_saw(cfg: &VocoderConfig, hz: f32, carrier_amp: f32) -> f32 {
    let n = 22_050;
    let m: Vec<f32> = sine(hz, n).iter().map(|v| v * 0.5).collect();
    let c: Vec<f32> = saw(110.0, n).iter().map(|v| v * carrier_amp).collect();
    let out = Vocoder::new(cfg.clone()).unwrap().render(&m, &c);
    rms(&out[n / 2..])
}

#[test]
fn flatten_copies_the_modulator_spectrum_regardless_of_the_carrier_tilt() {
    let db = |a: f32, b: f32| 20.0 * (a / b).log10();
    // 平坦化あり（既定）：低い声も高い声も同じくらいの大きさで出る
    let flat = VocoderConfig::new(SR);
    let tilt = db(
        level_through_saw(&flat, 4000.0, 1.0),
        level_through_saw(&flat, 500.0, 1.0),
    );
    assert!(tilt.abs() < 3.0, "flatten 1: {tilt:.2} dB");
    // 平坦化なし：鋸歯状波の傾き（高いほど弱い）が残る
    let mut keep = VocoderConfig::new(SR);
    keep.flatten = 0.0;
    let tilt0 = db(
        level_through_saw(&keep, 4000.0, 1.0),
        level_through_saw(&keep, 500.0, 1.0),
    );
    // 帯域の強さは周波数に反比例（3 オクターブで約 -9dB）
    assert!(tilt0 < -6.0, "flatten 0: {tilt0:.2} dB");
}

#[test]
fn output_level_follows_the_modulator_not_the_carrier() {
    for flatten in [0.0, 1.0] {
        let mut c = VocoderConfig::new(SR);
        c.flatten = flatten;
        let loud = level_through_saw(&c, 1000.0, 1.0);
        let quiet = level_through_saw(&c, 1000.0, 0.1);
        let ratio = 20.0 * (loud / quiet).log10();
        assert!(ratio.abs() < 1.0, "flatten {flatten}: {ratio:.2} dB");
    }
    // 平坦化ありでは、出力はモジュレーター（実効値 0.354）とほぼ同じ大きさ
    let out = level_through_saw(&VocoderConfig::new(SR), 1000.0, 1.0);
    let db = 20.0 * (out / (0.5 / 2.0_f32.sqrt())).log10();
    assert!(db.abs() < 3.0, "{db:.2} dB");
    let mut c = VocoderConfig::new(SR);
    c.flatten = 1.5;
    assert_eq!(
        Vocoder::new(c).unwrap_err(),
        VocoderError::OutOfRange("flatten")
    );
}

/// 低い帯域の正弦波（130Hz）を通したとき、包絡の波打ち（中心周波数の 2 倍）でできる横の成分（390Hz）が、
/// 元の成分（130Hz）に比べてどれだけ小さいか（dB）。
fn low_band_ripple_db(cfg: VocoderConfig, hz: f32) -> f32 {
    let n = 44_100;
    let s = sine(hz, n);
    let out = Vocoder::new(cfg).unwrap().render(&s, &s);
    let tail = &out[n / 2..];
    20.0 * (power_at(tail, hz * 3.0) / power_at(tail, hz)).log10()
}

#[test]
fn low_bands_have_a_steady_envelope() {
    // 既定の時間でも、立ち上がり・立ち下がりを短くしても、包絡の波打ちが音に乗らない
    let mut fast = VocoderConfig::new(SR);
    fast.attack_ms = 0.5;
    fast.release_ms = 5.0;
    for (c, limit) in [(VocoderConfig::new(SR), -60.0), (fast, -50.0)] {
        let db = low_band_ripple_db(c, 130.0);
        assert!(db < limit, "{db:.1} dB");
    }
}

#[test]
fn bright_modulators_with_aligned_harmonics_keep_their_highs() {
    // 声のように倍音の位相がそろったモジュレーター（鋸歯状波）の高い倍音と低い倍音の比が、出力でも保たれる
    // （整流の平均で強さを測ると、高い帯域を小さく見積もって暗くなる）
    let n = 44_100;
    let m = saw(110.0, n);
    let c = saw(110.0, n);
    let out = Vocoder::new(VocoderConfig::new(SR)).unwrap().render(&m, &c);
    let tail = &out[n / 2..];
    let ratio = |x: &[f32]| 20.0 * (power_at(x, 3960.0) / power_at(x, 440.0)).log10();
    let diff = ratio(tail) - ratio(&m[n / 2..]);
    assert!(diff.abs() < 3.0, "{diff:.2} dB");
}

#[test]
fn formant_shift_moves_the_spectrum_without_gaps() {
    // 1kHz の声の強さを、+12 半音なら 2kHz のキャリアの倍音に写す
    let n = 44_100;
    let (m, c) = (sine(1000.0, n), saw(100.0, n));
    let peak = |formant: f32| {
        let mut cfg = VocoderConfig::new(SR);
        cfg.formant = formant;
        let out = Vocoder::new(cfg).unwrap().render(&m, &c);
        let tail = &out[n / 2..];
        (power_at(tail, 1000.0), power_at(tail, 2000.0))
    };
    let (at1k, at2k) = peak(0.0);
    assert!(at1k > at2k * 5.0, "0: 1k = {at1k}, 2k = {at2k}");
    let (at1k, at2k) = peak(12.0);
    assert!(at2k > at1k * 5.0, "+12: 1k = {at1k}, 2k = {at2k}");
    // ずらしても帯域の和は平ら
    for formant in [-5.0, 7.0] {
        let mut cfg = VocoderConfig::new(SR);
        cfg.formant = formant;
        let db = ripple_db(&cfg);
        assert!(db < 3.0, "formant = {formant}, ripple = {db:.2} dB");
    }
}

#[test]
fn formant_shift_is_validated() {
    assert_eq!(VocoderConfig::new(SR).formant, 0.0);
    for bad in [30.0, f32::NAN] {
        let mut c = VocoderConfig::new(SR);
        c.formant = bad;
        assert_eq!(
            Vocoder::new(c).unwrap_err(),
            VocoderError::OutOfRange("formant")
        );
    }
    // ずらした後のいちばん高い帯域がナイキストを超える（10kHz の 4 倍）
    let mut c = VocoderConfig::cute_voice(SR);
    c.formant = 24.0;
    assert_eq!(
        Vocoder::new(c).unwrap_err(),
        VocoderError::OutOfRange("formant")
    );
    let mut c = VocoderConfig::cute_voice(SR);
    c.formant = 12.0;
    assert!(Vocoder::new(c).is_ok());
}

#[test]
fn emphasis_tilts_the_output_around_1khz() {
    // 4dB/オクターブ：250Hz（-2 オクターブ）と 4kHz（+2 オクターブ）の差は、強調なしより約 16dB 大きい
    let db = |a: f32, b: f32| 20.0 * (a / b).log10();
    let plain = VocoderConfig::new(SR);
    let mut tilted = VocoderConfig::new(SR);
    tilted.emphasis = 4.0;
    let tilt = |c: &VocoderConfig| {
        db(
            level_through_saw(c, 4000.0, 1.0),
            level_through_saw(c, 250.0, 1.0),
        )
    };
    let added = tilt(&tilted) - tilt(&plain);
    assert!((added - 16.0).abs() < 2.0, "{added:.2} dB");
    // 1kHz のあたりの大きさはほとんど変わらない
    let at1k = db(
        level_through_saw(&tilted, 1000.0, 1.0),
        level_through_saw(&plain, 1000.0, 1.0),
    );
    assert!(at1k.abs() < 1.5, "{at1k:.2} dB");
    let mut c = VocoderConfig::new(SR);
    c.emphasis = -1.0;
    assert_eq!(
        Vocoder::new(c).unwrap_err(),
        VocoderError::OutOfRange("emphasis")
    );
}

#[test]
fn cute_voice_shifts_formants_up_and_fits_low_sample_rates() {
    let c = VocoderConfig::cute_voice(SR);
    assert_eq!((c.formant, c.emphasis), (6.0, 4.0));
    assert_eq!(VocoderConfig::new(SR).emphasis, 0.0);
    // 22.05kHz ではずらした帯域がナイキストに届くので、フォルマントの量を下げて使える形にする
    let low = VocoderConfig::cute_voice(22_050.0);
    assert!(low.formant >= 0.0 && low.formant < 6.0, "{}", low.formant);
    assert!(Vocoder::new(low).is_ok());
}

/// 決まった種の白色雑音（振幅 `amp`）。
fn noise(n: usize, amp: f32) -> Vec<f32> {
    let mut s: u32 = 12_345;
    (0..n)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            (s as f32 / u32::MAX as f32 * 2.0 - 1.0) * amp
        })
        .collect()
}

#[test]
fn noise_gate_silences_room_noise_but_keeps_the_voice() {
    let n = 44_100;
    let c = saw(110.0, n);
    // 部屋のノイズ（約 -60dBFS）だけのモジュレーター：ゲートなしではキャリアが鳴り続け、ゲートで消える
    let room = noise(n, 0.0017);
    let mut open = VocoderConfig::new(SR);
    open.dry = 0.5;
    let mut gated = open.clone();
    gated.gate_db = -45.0;
    let level = |cfg: &VocoderConfig, m: &[f32]| {
        let out = Vocoder::new(cfg.clone()).unwrap().render(m, &c);
        rms(&out[n / 2..])
    };
    let cut = 20.0 * (level(&gated, &room) / level(&open, &room)).log10();
    assert!(cut < -25.0, "room noise: {cut:.1} dB");
    // 声（-10dBFS 前後の正弦波）はほとんど変わらない
    let voice: Vec<f32> = sine(800.0, n).iter().map(|v| v * 0.4).collect();
    let kept = 20.0 * (level(&gated, &voice) / level(&open, &voice)).log10();
    assert!(kept.abs() < 0.5, "voice: {kept:.2} dB");
}

#[test]
fn noise_gate_and_soft_clip_are_off_by_default_and_validated() {
    assert!(!VocoderConfig::new(SR).soft_clip);
    assert_eq!(
        VocoderConfig::new(SR).gate_db,
        pikopiko::vocoder::GATE_OFF_DB
    );
    assert_eq!(
        VocoderConfig::cute_voice(SR).gate_db,
        pikopiko::vocoder::GATE_OFF_DB
    );
    for bad in [-130.0, 3.0, f32::NAN] {
        let mut c = VocoderConfig::new(SR);
        c.gate_db = bad;
        assert_eq!(
            Vocoder::new(c).unwrap_err(),
            VocoderError::OutOfRange("gate_db")
        );
    }
}

#[test]
fn soft_clip_keeps_the_output_within_one() {
    let n = 22_050;
    let m = saw(220.0, n);
    let c = saw(110.0, n);
    let peak = |cfg: VocoderConfig| {
        Vocoder::new(cfg)
            .unwrap()
            .render(&m, &c)
            .iter()
            .fold(0.0_f32, |a, v| a.max(v.abs()))
    };
    let mut loud = VocoderConfig::new(SR);
    loud.gain = 20.0;
    loud.soft_clip = true;
    assert!(peak(loud.clone()) <= 1.0);
    let mut raw = loud;
    raw.soft_clip = false;
    assert!(peak(raw) > 1.5);
    // 0.8 までの音はソフトクリップの有無で同じ
    let quiet_m: Vec<f32> = m.iter().map(|v| v * 0.1).collect();
    let mut on = VocoderConfig::new(SR);
    on.soft_clip = true;
    let mut off = on.clone();
    off.soft_clip = false;
    let a = Vocoder::new(on).unwrap().render(&quiet_m, &c);
    let b = Vocoder::new(off).unwrap().render(&quiet_m, &c);
    assert!(a.iter().all(|v| v.abs() < 0.8));
    assert_eq!(a, b);
}
