//! `va` のエフェクト。
//! 既定値では音を変えないこと（`tests/determinism.rs` のハッシュ）、効いたときの数値、
//! 自己発振しないことを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

/// `from`〜`to` 秒の左チャンネルの、`hz` の成分の大きさ（Goertzel）。
fn tone_at(pcm: &[[f32; 2]], from: f32, to: f32, hz: f32) -> f32 {
    let a = ((from * SR as f32) as usize).min(pcm.len());
    let b = ((to * SR as f32) as usize).min(pcm.len());
    if b <= a {
        return 0.0;
    }
    let w = 2.0 * std::f32::consts::PI * hz / SR as f32;
    let k = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for f in &pcm[a..b] {
        let s0 = f[0] + k * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - k * s1 * s2).max(0.0).sqrt() / (b - a) as f32
}

fn rms(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = ((from * SR as f32) as usize).min(pcm.len());
    let b = ((to * SR as f32) as usize).min(pcm.len());
    if b <= a {
        return 0.0;
    }
    (pcm[a..b].iter().map(|f| f[0] * f[0]).sum::<f32>() / (b - a) as f32).sqrt()
}

const C5: f32 = 523.25;

/// t60 で、サイン波の c4 を 2 秒鳴らして離す（`%shimmer` だけ変える）。
fn shimmer_song(shimmer: u32, size: u32) -> String {
    format!(
        "#synth va\nA t60 @3 %release=40 %rev=70 %rev_size={size} %rev_damp=0 %shimmer={shimmer} o4 l2 c r1 r1 r1 r1"
    )
}

#[test]
fn shimmer_adds_octave_up_to_the_tail() {
    let dry = render(&shimmer_song(0, 90));
    let wet = render(&shimmer_song(100, 90));
    // 鳴らしている間（〜2 秒）はほぼ同じ。離した後の残響に 1 オクターブ上（c5）が出る（ルームは遅れを
    // ゆらす FDN なので c5 の成分は少し広がり、1 点の値は前の櫛形フィルターの形より小さい）
    let (d, w) = (tone_at(&dry, 2.5, 4.0, C5), tone_at(&wet, 2.5, 4.0, C5));
    assert!(w > d * 10.0 && w > 0.0001, "{d} {w}");
    // 残響が長くなる
    assert!(rms(&wet, 4.0, 5.0) > rms(&dry, 4.0, 5.0) * 3.0);
    // 余韻の見積もりも伸びる（書き出した長さ）
    assert!(wet.len() > dry.len());
}

#[test]
fn shimmer_never_runs_away() {
    // どの残響の長さでも、最大のシマーで鳴りやむ（自己発振しない）
    for size in [0, 30, 50, 70, 90, 100] {
        let pcm = render(&shimmer_song(100, size));
        assert!(pcm
            .iter()
            .flatten()
            .all(|s| s.is_finite() && s.abs() <= 1.0));
        let end = pcm.len() as f32 / SR as f32;
        let tail = rms(&pcm, end - 0.5, end);
        assert!(tail < 0.005, "size {size}: {tail}");
    }
}

#[test]
fn shimmer_off_is_unchanged() {
    // `%shimmer=0` を書いても書かなくても同じ音（使うまで計算しない）
    let a = render("#synth va\nA t120 @1 %rev=60 o4 l4 c e g >c");
    let b = render("#synth va\nA t120 @1 %rev=60 %shimmer=0 o4 l4 c e g >c");
    assert_eq!(a, b);
}

/// `from`〜`to` 秒の、`lo`〜`hi` Hz の帯域の力（4Hz おきの成分の 2 乗の平均。ノイズでも安定する）。
fn band_at(pcm: &[[f32; 2]], from: f32, to: f32, lo: f32, hi: f32) -> f32 {
    let mut sum = 0.0;
    let mut n = 0;
    let mut f = lo;
    while f <= hi {
        sum += tone_at(pcm, from, to, f).powi(2);
        n += 1;
        f += 4.0;
    }
    sum / n as f32
}

/// 0.25 秒ごとの帯域の大きさの、最大と最小の比（谷が動くと大きくなる）。
fn sweep_ratio(pcm: &[[f32; 2]], lo: f32, hi: f32) -> f32 {
    let v: Vec<f32> = (0..12)
        .map(|i| {
            let t = 0.5 + i as f32 * 0.25;
            band_at(pcm, t, t + 0.25, lo, hi)
        })
        .collect();
    let max = v.iter().cloned().fold(0.0, f32::max);
    let min = v.iter().cloned().fold(f32::MAX, f32::min);
    max / min.max(1e-9)
}

/// ノイズ（@4）を 4 秒鳴らす。`fx` に `%phaser=…` などを書く。
fn noise_song(fx: &str) -> String {
    format!("#synth va\nA t60 @4 %release=5 {fx} o4 c1")
}

#[test]
fn phaser_moves_notches() {
    let dry = render(&noise_song(""));
    let wet = render(&noise_song("%phaser=100 %ph_rate=5 %ph_fb=60"));
    let (d, w) = (
        sweep_ratio(&dry, 600.0, 1000.0),
        sweep_ratio(&wet, 600.0, 1000.0),
    );
    assert!(d < 1.6, "dry {d}");
    assert!(w > d * 2.0, "dry {d} wet {w}");
}

#[test]
fn flanger_moves_notches() {
    let dry = render(&noise_song(""));
    let wet = render(&noise_song("%flanger=100 %fl_rate=5 %fl_fb=60"));
    let (d, w) = (
        sweep_ratio(&dry, 600.0, 1000.0),
        sweep_ratio(&wet, 600.0, 1000.0),
    );
    assert!(w > d * 2.0, "dry {d} wet {w}");
}

#[test]
fn modulation_effects_are_stable_and_off_is_unchanged() {
    // 帰還を最大にしても、大きくなりすぎず鳴りやむ
    for fx in [
        "%phaser=100 %ph_fb=90 %ph_rate=200",
        "%flanger=100 %fl_fb=90 %fl_rate=200",
        "%phaser=100 %ph_fb=90 %flanger=100 %fl_fb=90",
    ] {
        let pcm = render(&format!("#synth va\nA t120 @1 {fx} o4 l4 c e g >c"));
        assert!(pcm
            .iter()
            .flatten()
            .all(|s| s.is_finite() && s.abs() <= 1.0));
        let end = pcm.len() as f32 / SR as f32;
        assert!(rms(&pcm, end - 0.05, end) < 0.005, "{fx}");
    }
    // 0 を書いても書かなくても同じ音
    let a = render("#synth va\nA t120 @1 o4 l4 c e g >c");
    let b = render("#synth va\nA t120 @1 %phaser=0 %flanger=0 o4 l4 c e g >c");
    assert_eq!(a, b);
}

const A4: f32 = 440.0;

/// サイン波の a4 を 2 秒鳴らす。`fx` に `%crush_bits=…` などを書く。
fn sine_song(fx: &str) -> String {
    format!("#synth va\nA t60 @3 %release=5 {fx} o4 a2")
}

#[test]
fn crusher_reduces_bits() {
    let dry = render(&sine_song(""));
    let wet = render(&sine_song("%crush_bits=2"));
    // 粗く丸めると、奇数倍音（3 倍）が強く出る
    let h = |pcm: &[[f32; 2]]| tone_at(pcm, 0.5, 1.5, A4 * 3.0) / tone_at(pcm, 0.5, 1.5, A4);
    assert!(h(&dry) < 0.01, "{}", h(&dry));
    assert!(h(&wet) > 0.05, "{}", h(&wet));
}

#[test]
fn crusher_reduces_sample_rate() {
    let dry = render(&sine_song(""));
    // 2kHz で取り直すと、2000 - 440 = 1560Hz に折り返しの音が出る
    let wet = render(&sine_song("%crush_rate=20"));
    let img = |pcm: &[[f32; 2]]| tone_at(pcm, 0.5, 1.5, 2000.0 - A4) / tone_at(pcm, 0.5, 1.5, A4);
    assert!(img(&dry) < 0.01, "{}", img(&dry));
    assert!(img(&wet) > 0.1, "{}", img(&wet));
    // 0 を書いても書かなくても同じ音
    assert_eq!(dry, render(&sine_song("%crush_bits=0 %crush_rate=0")));
}

/// 小さめの音量のサイン波（リミッターがかからない大きさ）。
fn quiet_sine(note: &str, fx: &str) -> String {
    format!("#synth va\nA t60 @3 %release=5 %gain=30 v8 {fx} {note}")
}

#[test]
fn eq_boosts_and_cuts_around_the_center() {
    // eq_freq=57 は約 449Hz。a4（440Hz）の近く
    let amp = |src: String| {
        let pcm = render(&src);
        tone_at(&pcm, 0.3, 0.9, A4)
    };
    let dry = amp(quiet_sine("o4 a4", ""));
    let up = amp(quiet_sine("o4 a4", "%eq_freq=57 %eq_gain=36"));
    let down = amp(quiet_sine("o4 a4", "%eq_freq=57 %eq_gain=12"));
    // ±12dB はおよそ 4 倍・1/4 倍
    assert!((up / dry / 3.98 - 1.0).abs() < 0.15, "{}", up / dry);
    assert!((down / dry / 0.251 - 1.0).abs() < 0.15, "{}", down / dry);
    // 中心から離れた音（a7 = 3520Hz）はほとんど変わらない
    let far = |fx: &str| {
        let pcm = render(&quiet_sine("o7 a4", fx));
        tone_at(&pcm, 0.3, 0.9, A4 * 8.0)
    };
    let ratio = far("%eq_freq=57 %eq_gain=36 %eq_q=30") / far("");
    assert!((ratio - 1.0).abs() < 0.15, "{ratio}");
    // 24（0dB）を書いても書かなくても同じ音
    assert_eq!(
        render(&quiet_sine("o4 a4", "")),
        render(&quiet_sine("o4 a4", "%eq_gain=24 %eq_freq=80"))
    );
}

#[test]
fn compressor_evens_out_loud_and_quiet_notes() {
    let src = |fx: &str| format!("#synth va\nA t60 @3 %release=5 {fx} o4 l4 v15 a v6 a v15 a v6 a");
    let spread = |pcm: &[[f32; 2]]| rms(pcm, 2.3, 2.9) / rms(pcm, 3.3, 3.9);
    let dry = render(&src(""));
    let wet = render(&src("%comp=100 %comp_attack=5"));
    let (d, w) = (spread(&dry), spread(&wet));
    // 何もしなければ 9 段の差（約 4.7 倍）。コンプで差が縮む
    assert!(d > 4.0, "{d}");
    assert!(w < d * 0.6, "dry {d} wet {w}");
    assert!(wet
        .iter()
        .flatten()
        .all(|s| s.is_finite() && s.abs() <= 1.0));
    assert_eq!(dry, render(&src("%comp=0")));
}

/// `comp_attack=0`（即時）：持ち上げの大きいコンプでも、無音からの頭が飛び出さない。
/// 1ms では、追従値が追いつくまでの頭に持ち上げだけが掛かり、何もしないときよりずっと山が大きくなる。
#[test]
fn compressor_instant_attack_stops_the_overshoot() {
    let src = |att: u32| {
        format!(
            "#synth va\n#include \"@va/snare\"\nA t120 %master=25 $snare %comp=90 %comp_ratio=80 %comp_attack={att} %comp_release=6 %comp_makeup=100 o1 l4 v15 a v6 a v15 a v6 a"
        )
    };
    let peak = |pcm: &[[f32; 2]]| pcm.iter().flatten().fold(0.0f32, |m, s| m.max(s.abs()));
    let plain = peak(&render(
        "#synth va\nA t60 %master=25 @3 %release=5 o4 l4 v15 a r a r",
    ));
    let slow = peak(&render(&src(1)));
    let instant = peak(&render(&src(0)));
    // 1ms では頭が飛び出してリミッター（0.95）に当たる。即時なら、何もしないときと同じくらいに収まる
    assert!(slow > plain * 4.0, "1ms {slow} plain {plain}");
    assert!(instant < plain * 1.5, "instant {instant} plain {plain}");
}

/// `comp_mix`：100（既定）は今までと同じ音、0 は原音だけ、途中は原音とコンプの音を混ぜる（並列コンプ）。
/// 混ぜると、強い音と弱い音の差はコンプだけのときより大きく、何もしないときより小さい。
#[test]
fn compressor_mix_blends_the_original_for_parallel_compression() {
    let src = |fx: &str| format!("#synth va\nA t60 @3 %release=5 {fx} o4 l4 v15 a v6 a v15 a v6 a");
    let spread = |pcm: &[[f32; 2]]| rms(pcm, 2.3, 2.9) / rms(pcm, 3.3, 3.9);
    let wet = render(&src("%comp=100 %comp_attack=5"));
    assert_eq!(wet, render(&src("%comp=100 %comp_attack=5 %comp_mix=100")));
    assert_eq!(
        render(&src("")),
        render(&src("%comp=100 %comp_attack=5 %comp_mix=0"))
    );
    let (d, w) = (spread(&render(&src(""))), spread(&wet));
    let half = spread(&render(&src("%comp=100 %comp_attack=5 %comp_mix=50")));
    assert!(w < half && half < d, "dry {d} half {half} wet {w}");
}

/// `trim`（入口）と `fader`（出口）：100（既定）は今までと同じ音。`fader` 0 は送り（リバーブ）も含めて無音、
/// `trim` 50 は約半分。`trim` はバスで受けた音にも効く（送り先に書くと、集めた音がまとめて下がる）。
#[test]
fn trim_and_fader_scale_the_track() {
    let one = |fx: &str| render(&format!("#synth va\nA t120 @3 %rev=40 {fx} o4 a4 r4"));
    let plain = one("");
    assert_eq!(plain, one("%trim=100 %fader=100"));
    assert!(one("%fader=0").iter().flatten().all(|s| *s == 0.0));
    let half = rms(&one("%trim=50"), 0.05, 0.45) / rms(&plain, 0.05, 0.45);
    assert!((half - 0.5).abs() < 0.02, "{half}");
    let bus = |fx: &str| render(&format!("#synth va\nA t120 @3 %bus=2 o4 a4 r4\nB {fx} r2"));
    let ratio = rms(&bus("%trim=50"), 0.05, 0.45) / rms(&bus(""), 0.05, 0.45);
    assert!((ratio - 0.5).abs() < 0.02, "{ratio}");
    let ratio = rms(&bus("%fader=50"), 0.05, 0.45) / rms(&bus(""), 0.05, 0.45);
    assert!((ratio - 0.5).abs() < 0.02, "{ratio}");
}

/// フィルターの前の歪みを 2 倍のレートで計算すると（`fdrive_os`）、高い音を強く歪ませたときの
/// 折り返しが減る（48kHz で b6 ≒ 1976Hz のサイン波の 13 倍音 25.7kHz は 22.3kHz に折り返す）。
#[test]
fn filter_drive_oversampling_reduces_aliasing() {
    let src =
        |os: u32| format!("#synth va\nA t120 @3 %fdrive=100 %fdrive_os={os} %cutoff=127 o6 b1");
    let alias =
        |pcm: &[[f32; 2]]| tone_at(pcm, 0.3, 1.5, 22_288.0) + tone_at(pcm, 0.3, 1.5, 18_336.0);
    let (plain, over) = (render(&src(0)), render(&src(1)));
    assert!(
        alias(&over) * 2.0 < alias(&plain),
        "{} → {}",
        alias(&plain),
        alias(&over)
    );
}
