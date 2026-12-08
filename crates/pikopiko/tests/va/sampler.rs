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
    let mut synth = VaSynth::new(song.primary_synth(), SR, song.tracks.len());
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
    let mut synth = VaSynth::new(song.primary_synth(), SR, 1);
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

/// `hz` の成分の大きさ（Goertzel）。`from`〜`to` 秒。
fn tone_at(pcm: &[f32], from: f32, to: f32, hz: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let w = std::f32::consts::TAU * hz / SR as f32;
    let k = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for x in &pcm[a..b] {
        let s0 = x + k * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - k * s1 * s2).max(0.0).sqrt() / (b - a) as f32
}

#[test]
fn every_note_of_a_chord_plays_the_recording() {
    // 和音の 2 音目から先も録音を鳴らす（以前は旋律の発振器のスーパーソウで鳴っていた）。
    // 録音は 480Hz のサイン波なので、1 オクターブ上の音は 960Hz だけを足し、ほかの倍音は出さない
    let set = |s: &mut VaSynth| s.set_sample(0, Some(sample())).unwrap();
    for mode in ["", "%poly=1"] {
        let pcm = render(&song(mode, "o4 'c > c'4"), set);
        let (f1, f2) = (
            tone_at(&pcm, 0.05, 0.2, 480.0),
            tone_at(&pcm, 0.05, 0.2, 960.0),
        );
        let other = tone_at(&pcm, 0.05, 0.2, 1440.0) + tone_at(&pcm, 0.05, 0.2, 720.0);
        assert!(f1 > 0.05 && f2 > 0.05, "{mode}: 480Hz {f1} 960Hz {f2}");
        assert!(other < f2 * 0.05, "{mode}: 録音にない成分 {other}");
    }
}

#[test]
fn a_chord_on_an_empty_slot_is_silent() {
    // 録音のないサンプラーは、単音と同じく和音・ポリフォニックでも鳴らない
    for mode in ["", "%poly=1"] {
        let pcm = render(&song(mode, "o4 'c e g'4"), |_| {});
        assert!(pcm.iter().all(|x| x.abs() < 1e-6), "{mode}");
    }
}

#[test]
fn chord_notes_restart_the_recording_on_each_chord() {
    // 一般的なサンプラーと同じく、和音を鳴らすたびに録音を頭から鳴らし直す。隙間なく続く和音（既定の音長）も、
    // 少し早く離した和音（`q7`）も同じ（1 回だけの録音でも 2 つ目の和音が鳴る）
    let set = |s: &mut VaSynth| s.set_sample(0, Some(sample())).unwrap();
    for mode in ["", "%poly=1"] {
        for gate in ["", "q7"] {
            // 1 オクターブ上の音は 0.25 秒で、元の高さの音は 0.5 秒で録音を読み終える。2 つ目の和音（0.5 秒から）でもまた鳴る
            let pcm = render(&song(mode, &format!("{gate} o4 'c > c'4 o4 'c > c'4")), set);
            assert!(
                tone_at(&pcm, 0.3, 0.42, 960.0) < 1e-3,
                "{mode} {gate}: 読み終えた後"
            );
            assert!(
                tone_at(&pcm, 0.55, 0.7, 960.0) > 0.05,
                "{mode} {gate}: 2 つ目の和音の上の音"
            );
            assert!(
                tone_at(&pcm, 0.55, 0.7, 480.0) > 0.05,
                "{mode} {gate}: 2 つ目の和音の下の音"
            );
        }
    }
}

/// 無音 0.25 秒 → 音 0.25 秒 → 無音 0.25 秒（録音は 0.75 秒）。ループ点は音の部分（12000〜24000 フレーム）。
fn island() -> Vec<f32> {
    let mut data = vec![0.0; SR as usize / 4];
    data.extend(sine(0.25));
    data.extend(vec![0.0; SR as usize / 4]);
    data
}

/// ループ点があれば、`%smp_loop` なしでも押している間ループの中を繰り返す（一般的なサンプラーと同じ）。
/// `smp_loop`・`smp_end` はループ点の前では効かず、`smp_start` は鳴らし始める位置として効く。
#[test]
fn loop_points_sustain_without_smp_loop() {
    let s = DrumSample::from_mono(&island(), SR)
        .unwrap()
        .with_root_key(60)
        .with_loop(12_000, 24_000);
    assert_eq!(s.loop_points(), Some((12_000, 24_000)));
    let set = |syn: &mut VaSynth| syn.set_sample(0, Some(s.clone())).unwrap();
    let held = render(&song("", "o4 c1"), set);
    // 頭の無音から鳴らし、0.25 秒で音に入り、その後は音の部分だけを繰り返す（後ろの無音へ行かない）
    assert!(rms(&held, 0.0, 0.2) < 0.01);
    // 1 回目の音の部分と同じ大きさで続く
    let (first, later) = (rms(&held, 0.3, 0.45), rms(&held, 1.0, 1.9));
    assert!(first > 0.05 && later > first * 0.9, "{first} {later}");
    // ループ点があれば `smp_loop`・`smp_end` は同じ音
    assert_eq!(held, render(&song("%smp_loop=1", "o4 c1"), set));
    assert_eq!(held, render(&song("%smp_end=50", "o4 c1"), set));
    // `smp_start` は鳴らし始める位置（音の部分から鳴らす）
    let skipped = render(&song("%smp_start=40", "o4 c1"), set);
    assert!(rms(&skipped, 0.0, 0.1) > first * 0.8);
    // ループ点がなければ今までどおり 1 回だけ
    let plain = DrumSample::from_mono(&island(), SR)
        .unwrap()
        .with_root_key(60);
    let once = render(&song("", "o4 c1"), |syn| {
        syn.set_sample(0, Some(plain.clone())).unwrap()
    });
    assert!(rms(&once, 1.0, 1.9) < 0.01);
}

/// ループ点は録音の中に収め、始まりが終わり以上ならループしない。
#[test]
fn loop_points_are_clamped() {
    let s = || DrumSample::from_mono(&sine(0.1), SR).unwrap();
    assert_eq!(
        s().with_loop(100, 1_000_000).loop_points(),
        Some((100, 4_800))
    );
    assert_eq!(s().with_loop(500, 500).loop_points(), None);
    assert_eq!(s().with_loop(9_000, 9_500).loop_points(), None);
}

/// ドラムの差し替えはループ点があっても 1 回だけ鳴らす。
#[test]
fn drum_samples_ignore_loop_points() {
    use pikopiko::synth::va::engine::tone;
    let s = DrumSample::from_mono(&island(), SR)
        .unwrap()
        .with_loop(12_000, 24_000);
    let pcm = render("#synth va\nA t120 @5 o2 c1", |syn| {
        syn.set_drum_sample(tone::KICK, Some(s.clone())).unwrap()
    });
    assert!(rms(&pcm, 1.0, 1.9) < 0.01);
}

/// `#sample` の `loop=`・WAV の `smpl` チャンク・`loop=off` が va のサンプラーに渡る。
#[test]
fn sample_directive_sets_the_loop_points() {
    use pikopiko::compiler::include::Files;
    let d = std::env::temp_dir().join(format!("pikopiko-va-loop-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let frames: Vec<[f32; 2]> = island().iter().map(|&v| [v, v]).collect();
    let wav = pikopiko::export::wav::encode_pcm16(&frames, SR);
    std::fs::write(d.join("island.wav"), &wav).unwrap();
    // `smpl` チャンク（ループ 1 つ。終わりは含む位置）を足した WAV
    let mut smpl = wav.clone();
    let mut chunk = vec![0u8; 36 + 24];
    chunk[28..32].copy_from_slice(&1u32.to_le_bytes());
    chunk[44..48].copy_from_slice(&12_000u32.to_le_bytes());
    chunk[48..52].copy_from_slice(&23_999u32.to_le_bytes());
    smpl.extend_from_slice(b"smpl");
    smpl.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
    smpl.extend_from_slice(&chunk);
    let riff = (smpl.len() - 8) as u32;
    smpl[4..8].copy_from_slice(&riff.to_le_bytes());
    std::fs::write(d.join("smpl.wav"), &smpl).unwrap();

    let files = Files::new(&d);
    let points = |head: &str| {
        let opts = pikopiko::CompileOptions::default()
            .with_synths(pikopiko::synth::ALL)
            .with_include(Some(&files));
        let src = format!("#synth va\n{head}\nA @14 o4 c4");
        let (song, diags) = pikopiko::compile_with(&src, &opts);
        assert!(diags.is_empty(), "{head}: {diags:?}");
        let song = song.unwrap();
        let synth = VaSynth::new(song.primary_synth(), SR, song.tracks.len());
        synth.sample(0).unwrap().loop_points()
    };
    let both = Some((12_000, 24_000));
    assert_eq!(points("#sample 0 \"island.wav\" loop=12000,24000"), both);
    assert_eq!(
        points("#sample 0 \"island.wav\" loop=12000"),
        Some((12_000, 36_000))
    );
    assert_eq!(points("#sample 0 \"smpl.wav\""), both);
    assert_eq!(points("#sample 0 \"smpl.wav\" loop=off"), None);
    assert_eq!(points("#sample 0 \"island.wav\""), None);
    std::fs::remove_dir_all(&d).ok();
}
