//! `va` のグラニュラー（トラックごとのインサート `%grain` と `%gr_*`）。
//! 使わなければ音を変えないこと（`tests/va/determinism.rs` のハッシュ）、粒の雲が鳴ること・
//! 高さ・凍結・音の高さに合わせる並び・拍に合わせる刻み・大きくなりすぎないこと・プチノイズが
//! 出ないことを数値で確かめる。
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

fn rms(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let s = range(pcm, from, to);
    if s.is_empty() {
        return 0.0;
    }
    (s.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>() / (2 * s.len()) as f32).sqrt()
}

/// `from`〜`to` 秒の左チャンネルの、`hz` の成分の大きさ（Goertzel）。
fn tone_at(pcm: &[[f32; 2]], from: f32, to: f32, hz: f32) -> f32 {
    let s = range(pcm, from, to);
    if s.is_empty() {
        return 0.0;
    }
    let w = 2.0 * std::f32::consts::PI * hz / SR as f32;
    let k = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for f in s {
        let s0 = f[0] + k * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - k * s1 * s2).max(0.0).sqrt() / s.len() as f32
}

const A4: f32 = 440.0;
const A5: f32 = 880.0;
const C5: f32 = 523.25;

/// t60 で、サイン波の a4 を 1 秒（4 分音符）鳴らしてから 8 秒休む。`params` でグラニュラーの形を足す。
fn song(grain: u32, params: &str) -> String {
    format!("#synth va\nA t60 @3 %release=5 %grain={grain} {params} o4 l4 a r1 r1")
}

#[test]
fn grains_keep_sounding_after_the_note() {
    // 読む位置を後ろ（1.5 秒前あたり）にすると、音を離した後も録った音を粒で鳴らし続ける
    let dry = render(&song(0, ""));
    let wet = render(&song(100, "%gr_pos=50 %gr_spread=10"));
    assert!(rms(&dry, 1.7, 2.4) < 1e-4, "{}", rms(&dry, 1.7, 2.4));
    assert!(rms(&wet, 1.7, 2.4) > 0.01, "{}", rms(&wet, 1.7, 2.4));
    // 余韻の見積もり（書き出した長さ）も伸びる
    assert!(wet.len() > dry.len());
}

#[test]
fn grain_pitch_shifts_the_cloud() {
    // 36 = 1 オクターブ上。粒の中に a5 が出て、a4 より大きい
    let up = render(&song(100, "%gr_pitch=36 %gr_pos=40 %gr_size=60"));
    let (a4, a5) = (tone_at(&up, 1.4, 2.1, A4), tone_at(&up, 1.4, 2.1, A5));
    assert!(a5 > a4 * 4.0 && a5 > 1e-3, "{a4} {a5}");
    // ずれなし（24）では逆
    let same = render(&song(100, "%gr_pos=40 %gr_size=60"));
    let (a4, a5) = (tone_at(&same, 1.4, 2.1, A4), tone_at(&same, 1.4, 2.1, A5));
    assert!(a4 > a5 * 4.0, "{a4} {a5}");
}

#[test]
fn freeze_holds_the_recorded_sound() {
    // 鳴らしている途中で凍結すると、録るのを止めて、その音を鳴らし続ける（余韻の上限まで）
    let src = "#synth va\nA t60 @3 %release=5 %grain=100 %gr_pos=5 %gr_spread=5 o4 l8 a %gr_freeze=1 a r1 r1";
    let pcm = render(src);
    assert!(rms(&pcm, 3.0, 4.0) > 0.01, "{}", rms(&pcm, 3.0, 4.0));
    assert!(tone_at(&pcm, 3.0, 4.0, A4) > 1e-3);
    // 凍結しなければ、そのころには録った音（無音）を読んでいて鳴りやんでいる
    let src = "#synth va\nA t60 @3 %release=5 %grain=100 %gr_pos=5 %gr_spread=5 o4 l8 a a r1 r1";
    let pcm = render(src);
    assert!(rms(&pcm, 3.0, 4.0) < 1e-3, "{}", rms(&pcm, 3.0, 4.0));
}

#[test]
fn position_can_move_over_time() {
    // 読む位置も、時間変化（`%名前=値,音長`）で動かせる
    let pcm = render(
        "#synth va\nA t60 @3 %release=5 %grain=100 o4 l4 a %gr_freeze=1 %gr_pos=0 %gr_pos=100,1 r1",
    );
    assert!(rms(&pcm, 1.2, 2.0) > 0.005);
}

#[test]
fn tracked_grains_take_the_pitch_of_the_note() {
    // a4 を録って凍結し、同じ所から短い粒を読む。粒が並ぶ速さを鳴らしている音の高さに合わせるので、
    // 録った音が a4 のままでも、c5 を鳴らせば c5 の音になる（和音の進行に沿って音程感のある質感が
    // 動く、colour bass の刻んだ音の作り方）
    let src = |note: &str| {
        format!(
            "#synth va\nA t60 @0 %grain=100 %gr_track=1 %gr_size=5 %gr_pos=0 %gr_spread=0 %gr_width=0 o4 l8 a %gr_freeze=1 {note}2"
        )
    };
    let a = render(&src("a"));
    let (at_a, at_c) = (tone_at(&a, 0.8, 2.0, A4), tone_at(&a, 0.8, 2.0, C5));
    assert!(at_a > at_c * 4.0 && at_a > 1e-3, "{at_a} {at_c}");
    let c = render(&src(">c"));
    let (at_a, at_c) = (tone_at(&c, 0.8, 2.0, A4), tone_at(&c, 0.8, 2.0, C5));
    assert!(at_c > at_a * 4.0 && at_c > 1e-3, "{at_a} {at_c}");
}

#[test]
fn synced_grains_follow_the_beat() {
    // 1 粒 = 16 分音符（t120 で 0.125 秒）、両端だけ丸めた芯の太い粒で、粒ごとの山が拍に並ぶ
    let pcm = render(
        "#synth va\nA t120 @3 %release=5 %grain=100 %gr_sync=1 %gr_size=60 %gr_atk=12 %gr_dcy=12 %gr_pos=0 %gr_spread=0 o4 l1 a a",
    );
    // 0.5〜1.5 秒を 1/64 秒ずつに分けた RMS の、16 分音符（8 区切り）ごとの並びの自己相関
    let frame = SR as usize / 64;
    let start = SR as usize / 2;
    let env: Vec<f32> = (0..64)
        .map(|i| {
            let s = &pcm[start + i * frame..start + (i + 1) * frame];
            (s.iter().map(|f| f[0] * f[0]).sum::<f32>() / frame as f32).sqrt()
        })
        .collect();
    let mean = env.iter().sum::<f32>() / env.len() as f32;
    let corr = |lag: usize| -> f32 {
        (0..env.len() - lag)
            .map(|i| (env[i] - mean) * (env[i + lag] - mean))
            .sum()
    };
    // 粒の周期（8 区切り）でよく似て、半周期（4 区切り）でずれる
    assert!(corr(8) > corr(4), "{} {}", corr(8), corr(4));
}

#[test]
fn dense_grains_do_not_blow_up() {
    // いちばん濃く・長く・高い設定でも、重なりの数で割るので大きくなりすぎない（最後はリミッター）
    let pcm = render(
        "#synth va\nA t120 @1 %grain=100 %gr_density=2000 %gr_size=500 %gr_pitch=48 %gr_jitter=100 %gr_rev=50 %gr_spread=100 %rev=100 o4 l1 'c e g' 'f a > c' r r\nB @0 %grain=100 %gr_track=1 %gr_size=5 o5 l1 c e",
    );
    assert!(pcm.iter().all(|f| f[0].is_finite() && f[1].is_finite()));
    let peak = pcm
        .iter()
        .fold(0.0f32, |m, f| m.max(f[0].abs()).max(f[1].abs()));
    assert!(peak <= 1.0, "{peak}");
}

#[test]
fn grains_do_not_click() {
    // 粒は窓で始まり・終わり、凍結の切り替えでできる継ぎ目も整えるので、粒の音の中で波形が一瞬で
    // 跳ばない（整えないと、継ぎ目を読んだ所でサイン波の差の約 9 倍跳んだ）。逆再生・凍結の切り替えを
    // 含む。粒の高さはそろえる（どの粒も a4 なので、重ねても a4 のサイン波の大きさが変わるだけになる）。
    // 元の音の鳴り始めの段差を粒が拾わないよう、元の音はゆっくり立ち上げる
    let src = "#synth va\nA t60 @3 %gain=30 %attack=20 %release=10 %grain=100 %gr_size=100 %gr_pos=20 %gr_spread=60 %gr_rev=50 %gr_density=60 o4 l4 a %gr_freeze=1 r1 %gr_freeze=0 a r1";
    let pcm = render(src);
    let jump = pcm
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).abs().max((w[1][1] - w[0][1]).abs()))
        .fold(0.0f32, f32::max);
    let peak = pcm
        .iter()
        .fold(0.0f32, |m, f| m.max(f[0].abs()).max(f[1].abs()));
    // 振幅 peak の a4 のサイン波の隣り合うサンプルの差は peak × 2π × 440 / 48000 ≒ peak × 0.058。
    // プチノイズがあればこれを大きく超える
    assert!(peak > 0.05, "{peak}");
    assert!(jump < peak * 0.08, "{jump} {peak}");
}

/// e5（a4 の 5 度上、コードの音）と c#5（長 3 度上、マイナーでは使わない音）。
const E5: f32 = 659.26;
const CS5: f32 = 554.37;

#[test]
fn chord_mode_scatters_grains_over_the_chord() {
    // a4 を録り、粒の高さをマイナー（0・3・7）から 1 オクターブまで選ぶ：e5（7）と a5（12）が出て、
    // マイナーでは使わない c#5（4）は出ない
    let src = |chord: u32| {
        format!(
            "#synth va\nA t60 @3 %grain=100 %gr_chord={chord} %gr_crange=4 %gr_size=60 %gr_pos=0 %gr_spread=0 %gr_density=80 o4 l1 a"
        )
    };
    let pcm = render(&src(4));
    let (e5, a5, cs5) = (
        tone_at(&pcm, 0.5, 3.5, E5),
        tone_at(&pcm, 0.5, 3.5, A5),
        tone_at(&pcm, 0.5, 3.5, CS5),
    );
    assert!(e5 > cs5 * 4.0 && a5 > cs5 * 4.0, "{e5} {a5} {cs5}");
    // コードモードなしなら、a4 のまま
    let off = render(&src(0));
    assert!(tone_at(&off, 0.5, 3.5, A4) > tone_at(&off, 0.5, 3.5, E5) * 4.0);
}

#[test]
fn strummed_chord_grains_climb_in_order() {
    // 拍に合わせて上がる順に選ぶと、粒のアルペジオになる（16 分音符ごとに a4 → c5 → e5 → a5）
    let pcm = render(
        "#synth va\nA t60 @3 %grain=100 %gr_chord=4 %gr_crange=4 %gr_strum=1 %gr_sync=1 %gr_size=200 %gr_atk=5 %gr_dcy=20 %gr_pos=0 %gr_spread=0 o4 l1 a",
    );
    // t60 の 16 分音符は 0.25 秒。4 粒目（0.75〜1.0 秒）は 1 オクターブ上、5 粒目（1.0〜1.25 秒）は元の高さ
    let at = |from: f32, hz: f32| tone_at(&pcm, from + 0.02, from + 0.15, hz);
    assert!(
        at(0.75, A5) > at(0.75, A4) * 2.0,
        "{} {}",
        at(0.75, A5),
        at(0.75, A4)
    );
    assert!(
        at(1.0, A4) > at(1.0, A5) * 2.0,
        "{} {}",
        at(1.0, A4),
        at(1.0, A5)
    );
}

/// LFO の行き先 17〜19（読む位置・粒の長さ・かかり具合）で粒が動く。深さ 0 なら行き先を選んでも
/// 音は変わらない。
#[test]
fn lfo_moves_the_grains() {
    let base = "#synth va\nA t120 @1 %grain=60 %gr_size=40 %gr_spread=0 %lfo_rate=60";
    let plain = render(&format!("{base} o4 c1"));
    for dest in [17, 18, 19] {
        let zero = render(&format!("{base} %lfo_dest={dest} %lfo_depth=0 o4 c1"));
        assert_eq!(plain, zero, "行き先 {dest}・深さ 0");
        let moved = render(&format!("{base} %lfo_dest={dest} %lfo_depth=100 o4 c1"));
        let diff = plain
            .iter()
            .zip(&moved)
            .map(|(a, b)| (a[0] - b[0]).abs())
            .fold(0.0f32, f32::max);
        assert!(diff > 1e-3, "行き先 {dest}: {diff}");
    }
}
