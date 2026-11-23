//! `va` のサンプラー音色 `@14`：登録した録音を音符の高さで鳴らす。
//! 元の高さ・オクターブ・1 回だけと繰り返し・開始位置・スロット・登録の誤りを確かめる。
#![cfg(feature = "va")]

use pikopiko::synth::va::{DrumSample, SampleError, VaSynth};

const SR: u32 = 48_000;

/// 1 周期が 100 サンプル（480Hz）のサイン波を `secs` 秒。
fn sine(secs: f32) -> Vec<f32> {
    (0..(SR as f32 * secs) as usize)
        .map(|i| 0.8 * (i as f32 * std::f32::consts::TAU / 100.0).sin())
        .collect()
}

fn render(src: &str, setup: impl FnOnce(&mut VaSynth)) -> Vec<f32> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    let song = song.unwrap();
    let mut synth = VaSynth::new(&song.synth, SR, song.tracks.len());
    setup(&mut synth);
    pikopiko::render_to_vec_with(&song, SR, Box::new(synth))
        .iter()
        .map(|f| f[0])
        .collect()
}

/// ゼロを上向きに横切る回数（周波数の目安）。
fn crossings(pcm: &[f32], from: f32, to: f32) -> usize {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    pcm[a..b]
        .windows(2)
        .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
        .count()
}

fn rms(pcm: &[f32], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    (pcm[a..b].iter().map(|x| x * x).sum::<f32>() / (b - a) as f32).sqrt()
}

fn sample() -> DrumSample {
    DrumSample::from_mono(&sine(0.5), SR)
        .unwrap()
        .with_root_key(60)
}

fn song(extra: &str, notes: &str) -> String {
    format!("#synth va\nA t120 @14 %attack=0 %release=5 {extra} {notes}")
}

#[test]
fn plays_at_the_root_pitch_and_follows_the_note() {
    let set = |s: &mut VaSynth| s.set_sample(0, Some(sample())).unwrap();
    let root = render(&song("", "o4 c4"), set);
    let up = render(&song("", "o5 c4"), set);
    // 1 オクターブ上は 2 倍の速さで鳴るので、録音は半分の 0.25 秒で終わる。その前の 0.15 秒で数える
    let (a, b) = (crossings(&root, 0.05, 0.2), crossings(&up, 0.05, 0.2));
    // 480Hz の 0.15 秒で約 72 回。1 オクターブ上は 2 倍
    assert!((a as i32 - 72).abs() <= 3, "root {a}");
    assert!((b as i32 - 144).abs() <= 4, "octave {b}");
}

#[test]
fn one_shot_stops_and_loop_keeps_going() {
    let set = |s: &mut VaSynth| s.set_sample(0, Some(sample())).unwrap();
    // 録音は 0.5 秒。2 秒（1 全音符）のあいだ鳴らす
    let once = render(&song("", "o4 c1"), set);
    let looped = render(&song("%smp_loop=1", "o4 c1"), set);
    assert!(rms(&once, 1.0, 1.5) < 0.01);
    assert!(rms(&looped, 1.0, 1.5) > 0.05);
}

#[test]
fn start_position_skips_the_head() {
    // 前半が無音、後半が音の録音
    let mut data = vec![0.0; SR as usize / 4];
    data.extend(sine(0.25));
    let s = DrumSample::from_mono(&data, SR).unwrap().with_root_key(60);
    let set = |syn: &mut VaSynth| syn.set_sample(0, Some(s.clone())).unwrap();
    let head = render(&song("", "o4 c4"), set);
    let skipped = render(&song("%smp_start=50", "o4 c4"), set);
    assert!(rms(&head, 0.0, 0.2) < 0.01);
    assert!(rms(&skipped, 0.0, 0.2) > 0.05);
}

/// 終了位置：区間の外（前の無音・後ろの音）は鳴らず、100 なら今までどおり最後まで鳴る。
#[test]
fn end_position_cuts_the_tail_and_makes_slices() {
    // 無音 0.25 秒 → 音 0.25 秒 → 無音 0.25 秒 → 音 0.25 秒（録音は 1 秒）
    let mut data = vec![0.0; SR as usize / 4];
    data.extend(sine(0.25));
    data.extend(vec![0.0; SR as usize / 4]);
    data.extend(sine(0.25));
    let s = DrumSample::from_mono(&data, SR).unwrap().with_root_key(60);
    let set = |syn: &mut VaSynth| syn.set_sample(0, Some(s.clone())).unwrap();
    let whole = render(&song("", "o4 c1"), set);
    let same = render(&song("%smp_end=100", "o4 c1"), set);
    assert_eq!(whole, same);
    // 25〜50%（最初の音）だけ：0.25〜0.5 秒の録音が、0.25 秒で鳴って止まる
    let first = render(&song("%smp_start=25 %smp_end=50", "o4 c1"), set);
    assert!(rms(&first, 0.0, 0.2) > 0.05);
    assert!(rms(&first, 0.3, 1.0) < 0.01);
    // 75〜100%（最後の音）は、最初の音を含まない
    let last = render(&song("%smp_start=75", "o4 c1"), set);
    assert!(rms(&last, 0.0, 0.2) > 0.05);
}

/// 繰り返しは区間の中だけで回る。
#[test]
fn loop_stays_inside_the_slice() {
    let mut data = vec![0.0; SR as usize / 2];
    data.extend(sine(0.5));
    let s = DrumSample::from_mono(&data, SR).unwrap().with_root_key(60);
    let set = |syn: &mut VaSynth| syn.set_sample(0, Some(s.clone())).unwrap();
    // 後半の音（50〜100%）の区間を繰り返すと、2 秒のあいだ音が続く（前半の無音に戻らない）
    let out = render(&song("%smp_loop=1 %smp_start=50 %smp_end=99", "o4 c1"), set);
    assert!(rms(&out, 1.0, 1.5) > 0.05);
}

#[test]
fn smp_end_range_is_checked() {
    let (_, diags) = pikopiko::synth::compile(&song("%smp_end=101", "o4 c4"));
    assert!(!diags.is_empty());
}

#[test]
fn slots_are_chosen_by_smp() {
    let loud = DrumSample::from_mono(&sine(0.5), SR)
        .unwrap()
        .with_root_key(60);
    let quiet = DrumSample::from_mono(&sine(0.5).iter().map(|x| x * 0.1).collect::<Vec<_>>(), SR)
        .unwrap()
        .with_root_key(60);
    let set = |s: &mut VaSynth| {
        s.set_sample(0, Some(loud.clone())).unwrap();
        s.set_sample(3, Some(quiet.clone())).unwrap();
    };
    let a = render(&song("", "o4 c4"), set);
    let b = render(&song("%smp=3", "o4 c4"), set);
    assert!(rms(&a, 0.05, 0.4) > rms(&b, 0.05, 0.4) * 4.0);
}

#[test]
fn an_empty_slot_is_silent_and_bad_slots_are_errors() {
    let pcm = render(&song("", "o4 c4"), |_| {});
    assert!(pcm.iter().all(|x| x.abs() < 1e-6));
    let (song, _) = pikopiko::synth::compile("#synth va\nA @14 o4 c4");
    let song = song.unwrap();
    let mut synth = VaSynth::new(&song.synth, SR, 1);
    assert_eq!(
        synth.set_sample(8, Some(sample())),
        Err(SampleError::BadSlot(8))
    );
    assert!(synth.set_sample(7, Some(sample())).is_ok());
    assert!(synth.sample(7).is_some());
}

#[test]
fn a_chord_does_not_break_the_sampler() {
    let set = |s: &mut VaSynth| s.set_sample(0, Some(sample())).unwrap();
    let pcm = render(&song("", "o4 'c e g'4"), set);
    assert!(pcm.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
    assert!(rms(&pcm, 0.05, 0.4) > 0.05);
}
