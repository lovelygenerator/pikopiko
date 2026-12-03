//! `va` の変調（2 つ目の LFO、LFO の行き先、音程のエンベロープ）。
//! 既定値では音を変えないこと（`tests/va/determinism.rs` のハッシュ）、効いたときの数値を確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn span(pcm: &[[f32; 2]], from: f32, to: f32) -> &[[f32; 2]] {
    let a = ((from * SR as f32) as usize).min(pcm.len());
    let b = ((to * SR as f32) as usize).min(pcm.len());
    &pcm[a..b.max(a)]
}

fn rms(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let s = span(pcm, from, to);
    if s.is_empty() {
        return 0.0;
    }
    (s.iter().map(|f| f[0] * f[0]).sum::<f32>() / s.len() as f32).sqrt()
}

/// 0 をまたいだ回数から求めた、おおよその周波数（Hz）。
fn freq(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let s = span(pcm, from, to);
    let n = s
        .windows(2)
        .filter(|w| (w[0][0] < 0.0) != (w[1][0] < 0.0))
        .count();
    n as f32 / 2.0 / (to - from)
}

/// 2 つ目の LFO は 1 つ目と同じ意味で、音量へ向けると同じ音になる（ランダム以外）。
#[test]
fn second_lfo_matches_the_first() {
    let one =
        render("#synth va\nA t120 @3 %lfo_dest=2 %lfo_depth=100 %lfo_wave=3 %lfo_sync=4 o4 c1");
    let two =
        render("#synth va\nA t120 @3 %lfo2_dest=2 %lfo2_depth=100 %lfo2_wave=3 %lfo2_sync=4 o4 c1");
    assert_eq!(one, two);
    // 4 分音符ごとに大きい・小さいが入れ替わる（t120 で 0.5 秒）
    let (hi, lo) = (rms(&one, 0.05, 0.2), rms(&one, 0.3, 0.45));
    assert!(hi > lo * 5.0, "{hi} {lo}");
}

/// 2 つの LFO を別の行き先に同時に使える（音量とフィルターのワブル）。
#[test]
fn two_lfos_work_together() {
    let base = "#synth va\nA t120 @0 %cutoff=60 %res=30";
    let cutoff = render(&format!(
        "{base} %lfo_dest=1 %lfo_depth=60 %lfo_sync=8 o3 c1"
    ));
    let both = render(&format!(
        "{base} %lfo_dest=1 %lfo_depth=60 %lfo_sync=8 %lfo2_dest=2 %lfo2_depth=100 %lfo2_wave=3 %lfo2_sync=2 o3 c1"
    ));
    assert_ne!(cutoff, both);
    // 音量の LFO が 8 分音符で刻む（0.25 秒の前半が大きい）
    let (hi, lo) = (rms(&both, 0.5, 0.6), rms(&both, 0.65, 0.73));
    assert!(hi > lo * 5.0, "{hi} {lo}");
    // 書く順と LFO の番号を入れ替えても、同じ揺れ方なら同じ大きさ
    let swapped = render(&format!(
        "{base} %lfo2_dest=1 %lfo2_depth=60 %lfo2_sync=8 %lfo_dest=2 %lfo_depth=100 %lfo_wave=3 %lfo_sync=2 o3 c1"
    ));
    let d = both
        .iter()
        .zip(&swapped)
        .map(|(a, b)| (a[0] - b[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(d < 1e-4, "{d}");
}

/// 2 つ目の発振器の混ぜ具合を揺らす（行き先 5）。
#[test]
fn lfo_moves_osc2_mix() {
    let src = "#synth va\nA t120 @3 %osc2=3 %osc2_oct=4 %osc2_mix=50 %lfo_dest=5 %lfo_depth=100 %lfo_wave=3 %lfo_sync=8 o4 c1";
    let pcm = render(src);
    // 2 オクターブ上のサイン波が、前半は多く（100%）、後半は無い（0%）
    let hi = freq(&pcm, 0.1, 0.4);
    let lo = freq(&pcm, 0.6, 0.9);
    assert!(lo > 255.0 && lo < 270.0, "{lo}");
    assert!(hi > lo * 1.5, "{hi} {lo}");
    let flat = render("#synth va\nA t120 @3 %osc2=3 %osc2_oct=4 %osc2_mix=50 o4 c1");
    assert_ne!(pcm, flat);
}

/// 音程のエンベロープ：出だしは `penv` だけずれ、`pdecay` で元の高さへ戻る。
#[test]
fn pitch_envelope_starts_off_and_returns() {
    // +12 半音（1 オクターブ上）から戻る
    let pcm = render("#synth va\nA t120 @3 %penv=60 %pdecay=4 o4 a1");
    let head = freq(&pcm, 0.0, 0.004);
    let tail = freq(&pcm, 0.5, 1.5);
    assert!((tail - 440.0).abs() < 5.0, "{tail}");
    assert!(head > 700.0, "{head}");
    // -24 半音から上がる
    let up = render("#synth va\nA t120 @3 %penv=24 %pdecay=4 o4 a1");
    assert!(freq(&up, 0.0, 0.01) < 250.0);
    // 48 はずれなし（既定と同じ音）
    assert_eq!(
        render("#synth va\nA t120 @3 %penv=48 o4 a1"),
        render("#synth va\nA t120 @3 o4 a1")
    );
}

/// 音程のエンベロープは新しい音ごとに始め、つないだ音（`&`）では始め直さない。
#[test]
fn pitch_envelope_restarts_per_note_but_not_on_ties() {
    // 単音の形で測る（ポリフォニックでは前の音の余韻が重なる）
    let sep = render("#synth va\nA t120 @3 %poly=0 %penv=60 %pdecay=4 %release=1 o4 l2 a a");
    let tie = render("#synth va\nA t120 @3 %poly=0 %penv=60 %pdecay=4 %release=1 o4 l2 a & a");
    assert!(freq(&sep, 1.0, 1.004) > 700.0);
    assert!((freq(&tie, 1.0, 1.1) - 440.0).abs() < 15.0);
}

/// 和音の音にも同じ音程のエンベロープがかかる。
#[test]
fn pitch_envelope_applies_to_chords() {
    let plain = render("#synth va\nA t120 @3 o4 'a > a'1");
    let env = render("#synth va\nA t120 @3 %penv=60 %pdecay=10 o4 'a > a'1");
    // 出だしは高く（0 をまたぐ回数が多い）、後は同じくらい
    assert!(freq(&env, 0.0, 0.02) > freq(&plain, 0.0, 0.02) * 1.4);
    let (a, b) = (freq(&env, 0.8, 1.2), freq(&plain, 0.8, 1.2));
    assert!((a - b).abs() < b * 0.02, "{a} {b}");
}
