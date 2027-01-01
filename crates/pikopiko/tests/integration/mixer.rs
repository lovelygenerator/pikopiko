#![cfg(feature = "mixer")]
use std::sync::Arc;

use pikopiko::mixer::{limiter_latency_frames, mixer, MixerError, MAX_SOUNDS};
use pikopiko::{compile, render_to_vec, Command};

const SR: u32 = 8_000;

fn song(src: &str) -> Arc<pikopiko::Song> {
    Arc::new(compile(src).unwrap())
}

/// ミキサーの最後のリミッターの先読みの分だけ遅らせた音（頭は無音）。リミッターの上限より小さい音なら、
/// ミキサーの出す音はこれと同じになる。
fn delayed(r: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let d = limiter_latency_frames(SR) as usize;
    let mut v = vec![[0.0f32; 2]; d];
    v.extend_from_slice(r);
    v
}

#[test]
fn mixes_sounds_by_summing() {
    let a = song("A o4 c4");
    let b = song("#synth ay\nA o5 e4");
    let ra = delayed(&render_to_vec(&a, SR));
    let rb = delayed(&render_to_vec(&b, SR));
    let (mut h, mut m) = mixer(SR);
    h.play(a).unwrap();
    h.play(b).unwrap();
    let mut out = vec![[0.0f32; 2]; 1000];
    m.process_stereo(&mut out);
    for i in 0..1000 {
        let expect = (ra[i][0] + rb[i][0]).clamp(-1.0, 1.0);
        assert!((out[i][0] - expect).abs() < 1e-6, "frame {i}");
    }
    assert_eq!(m.sounding(), 2);
}

#[test]
fn finished_sounds_are_removed_and_returned() {
    let (mut h, mut m) = mixer(SR);
    let id = h.play(song("A c16")).unwrap();
    assert!(h.is_playing(id));
    let mut out = vec![[0.0f32; 2]; SR as usize];
    m.process_stereo(&mut out);
    assert_eq!(m.sounding(), 0);
    assert!(!h.is_playing(id));
    assert_eq!(h.send(id, Command::Pause), Err(MixerError::NotPlaying));
}

#[test]
fn looped_sounds_keep_playing_until_stopped() {
    let (mut h, mut m) = mixer(SR);
    let id = h.play_looped(song("A c16 * d16")).unwrap();
    let mut out = vec![[0.0f32; 2]; SR as usize * 2];
    m.process_stereo(&mut out);
    assert!(h.is_playing(id));
    assert!(out[out.len() - 2000..].iter().any(|f| f[0] != 0.0));
    h.stop(id).unwrap();
    m.process_stereo(&mut out[..10]);
    assert!(!h.is_playing(id));
    assert_eq!(h.active_count(), 0);
}

#[test]
fn commands_reach_the_player() {
    let (mut h, mut m) = mixer(SR);
    let id = h.play(song("A c1")).unwrap();
    h.send(id, Command::SetVolume(0.0)).unwrap();
    let mut out = vec![[0.0f32; 2]; 500];
    m.process_stereo(&mut out);
    assert!(out.iter().all(|f| f[0] == 0.0));
    h.send(id, Command::SetVolume(1.0)).unwrap();
    m.process_stereo(&mut out);
    assert!(out.iter().any(|f| f[0] != 0.0));
    h.set_master_volume(0.0).unwrap();
    m.process_stereo(&mut out);
    // リミッターの先読みの分（頭の数フレーム）は、音量を変える前の音が残る
    let d = limiter_latency_frames(SR) as usize;
    assert!(out[d..].iter().all(|f| f[0] == 0.0));
}

#[test]
fn stop_all() {
    let (mut h, mut m) = mixer(SR);
    for _ in 0..3 {
        h.play(song("A c1")).unwrap();
    }
    h.stop_all().unwrap();
    let mut out = vec![[0.0f32; 2]; 10];
    m.process_stereo(&mut out);
    assert_eq!(m.sounding(), 0);
    assert_eq!(h.active_count(), 0);
}

#[test]
fn limit_on_simultaneous_sounds() {
    let (mut h, _m) = mixer(SR);
    let s = song("A c1");
    for _ in 0..MAX_SOUNDS {
        h.play(s.clone()).unwrap();
    }
    assert_eq!(h.play(s), Err(MixerError::TooManySounds));
}

#[test]
fn interleaved_layouts() {
    let s = song("A c1");
    let r = delayed(&render_to_vec(&s, SR));
    for channels in [1usize, 2, 4] {
        let (mut h, mut m) = mixer(SR);
        h.play(s.clone()).unwrap();
        let mut out = vec![9.0f32; 600 * channels];
        m.process_interleaved(&mut out, channels);
        for i in 0..600 {
            let f = &out[i * channels..(i + 1) * channels];
            match channels {
                1 => assert!((f[0] - r[i][0]).abs() < 1e-6),
                _ => {
                    assert!((f[0] - r[i][0]).abs() < 1e-6);
                    assert!((f[1] - r[i][1]).abs() < 1e-6);
                    assert!(f[2..].iter().all(|x| *x == 0.0));
                }
            }
        }
    }
}

#[test]
fn position_follows_playback_and_clears_when_removed() {
    let (mut h, mut m) = mixer(SR);
    let id = h.play(song("A t120 c4 d4")).unwrap();
    assert_eq!(h.position(id), None, "オーディオスレッドに渡る前");
    let mut out = vec![[0.0f32; 2]; SR as usize / 4];
    m.process_stereo(&mut out);
    let p1 = h.position(id).expect("鳴っている間は位置がある");
    assert!(p1 > 0);
    m.process_stereo(&mut out);
    assert!(h.position(id).unwrap() > p1);
    h.stop(id).unwrap();
    m.process_stereo(&mut out);
    assert_eq!(h.position(id), None);
}

#[test]
fn fade_in_ramps_linearly_from_silence() {
    use std::time::Duration;
    let s = song("A o4 c1");
    let r = render_to_vec(&s, SR);
    let d = limiter_latency_frames(SR) as usize;
    let (mut h, mut m) = mixer(SR);
    // 0.1 秒 = 800 フレーム
    let mut p = pikopiko::Player::new(s, SR);
    p.handle(Command::SetLooping(false));
    h.play_player_with_fade_in(p, Duration::from_millis(100))
        .unwrap();
    let mut out = vec![[0.0f32; 2]; 1200];
    m.process_stereo(&mut out);
    // ミキサーの出す音は、リミッターの先読みの分（`d`）だけ遅れる
    assert!(out[..d].iter().all(|f| f[0] == 0.0));
    for i in 0..1200 - d {
        let g = ((i + 1) as f32 / 800.0).min(1.0);
        assert!((out[d + i][0] - r[i][0] * g).abs() < 1e-4, "frame {i}");
    }
    // 着いたら等倍（以降は掛け算なしで同じ音）
    assert_eq!(out[d + 1000][0], r[1000][0]);
}

#[test]
fn fade_to_changes_volume_and_keeps_playing() {
    use std::time::Duration;
    let s = song("A o4 c1");
    let r = delayed(&render_to_vec(&s, SR));
    let d = limiter_latency_frames(SR) as usize;
    let (mut h, mut m) = mixer(SR);
    let id = h.play(s).unwrap();
    let mut out = vec![[0.0f32; 2]; 400];
    m.process_stereo(&mut out);
    // すぐ半分に
    h.fade_to(id, 0.5, Duration::ZERO).unwrap();
    m.process_stereo(&mut out);
    // 先読みの分（頭の `d` フレーム）は、半分にする前の音が出る
    for i in d..400 {
        assert!((out[i][0] - r[400 + i][0] * 0.5).abs() < 1e-6, "frame {i}");
    }
    // 半分から等倍へ 400 フレームかけて戻す
    h.fade_to(id, 1.0, Duration::from_millis(50)).unwrap();
    m.process_stereo(&mut out);
    for i in d..400 {
        let g = 0.5 + 0.5 * (i - d + 1) as f32 / 400.0;
        assert!((out[i][0] - r[800 + i][0] * g).abs() < 1e-4, "frame {i}");
    }
    assert!(h.is_playing(id));
    // 範囲外の値は 0 に
    h.fade_to(id, f32::NAN, Duration::ZERO).unwrap();
    m.process_stereo(&mut out);
    assert!(out[d..].iter().all(|f| f[0] == 0.0));
    assert!(h.is_playing(id));
}

#[test]
fn fade_out_and_stop_removes_after_the_fade() {
    use std::time::Duration;
    let (mut h, mut m) = mixer(SR);
    let id = h.play_looped(song("A o4 * c4 d4")).unwrap();
    let mut out = vec![[0.0f32; 2]; 100];
    m.process_stereo(&mut out);
    h.fade_out_and_stop(id, Duration::from_millis(100)).unwrap();
    // 800 フレームの途中ではまだ鳴っている
    let mut out = vec![[0.0f32; 2]; 400];
    m.process_stereo(&mut out);
    assert!(out.iter().any(|f| f[0] != 0.0));
    assert!(h.is_playing(id));
    m.process_stereo(&mut out);
    assert!(!h.is_playing(id));
    assert_eq!(m.sounding(), 0);
    // 取り除かれた後は NotPlaying
    assert_eq!(
        h.fade_out_and_stop(id, Duration::ZERO),
        Err(MixerError::NotPlaying)
    );
    // 0 秒なら次の処理ですぐ止まる
    let id = h.play_looped(song("A o4 * c4")).unwrap();
    h.fade_out_and_stop(id, Duration::ZERO).unwrap();
    m.process_stereo(&mut out[..1]);
    assert!(!h.is_playing(id));
}

#[test]
fn looped_fade_in_starts_silent() {
    use std::time::Duration;
    let (mut h, mut m) = mixer(SR);
    let id = h
        .play_looped_with_fade_in(song("A o4 * c4"), Duration::from_secs(1))
        .unwrap();
    let mut out = vec![[0.0f32; 2]; 80];
    m.process_stereo(&mut out);
    // 最初の 80 フレームは 1% 以下の音量
    assert!(out.iter().all(|f| f[0].abs() <= 0.01));
    assert!(h.is_playing(id));
}

#[test]
fn notices_and_sfx_go_through_the_mixer() {
    use pikopiko::{Notice, Player, SfxChannels};
    let bgm = song("#synth ay\nA t120 l4 c @mark two d\nB r2\nC r2");
    let mut player = Player::new(bgm, SR);
    let coin = player
        .register_sfx(&compile("#synth ay\nA t240 @0 o6 c16").unwrap())
        .unwrap();
    let (mut h, mut m) = mixer(SR);
    let id = h.play_player(player).unwrap();
    h.play_sfx(id, coin, SfxChannels::AUTO, 0).unwrap();
    let mut out = vec![[0.0f32; 2]; SR as usize * 2];
    m.process_stereo(&mut out);
    let got: Vec<_> = std::iter::from_fn(|| h.poll_notice()).collect();
    assert_eq!(
        got,
        [
            (id, Notice::SfxFinished(coin)),
            (id, Notice::Marker { index: 0 }),
            (id, Notice::Finished),
        ]
    );
    assert!(h.poll_notice().is_none());
}

#[test]
fn output_eq_is_applied_after_mixing_and_before_master_volume() {
    use pikopiko::runtime::output::{Band, EqSettings, OutputEq};
    let s = song("A o4 l4 cdef");
    let dry = render_to_vec(&s, SR);
    let bands = [Band::HighCut1 { hz: 500.0 }];
    let (mut h, mut m) = mixer(SR);
    h.set_output_eq(EqSettings::new(&bands, SR).unwrap())
        .unwrap();
    h.set_master_volume(0.5).unwrap();
    h.play(s).unwrap();
    let mut out = vec![[0.0f32; 2]; 2000];
    m.process_stereo(&mut out);
    // 同じ EQ を直接かけてから全体の音量を掛けた値と一致する（リミッターの先読みの分だけ遅れる）
    let lag = limiter_latency_frames(SR) as usize;
    let mut eq = OutputEq::new(EqSettings::new(&bands, SR).unwrap());
    for (i, (o, d)) in out[lag..].iter().zip(&dry).enumerate() {
        let e = eq.process(*d);
        assert!(
            (o[0] - (e[0] * 0.5).clamp(-1.0, 1.0)).abs() < 1e-6,
            "frame {i}"
        );
        assert!(
            (o[1] - (e[1] * 0.5).clamp(-1.0, 1.0)).abs() < 1e-6,
            "frame {i}"
        );
    }
    // 外すと元の音に戻る
    h.set_output_eq(EqSettings::flat(SR)).unwrap();
    h.set_master_volume(1.0).unwrap();
    let mut rest = vec![[0.0f32; 2]; 100];
    m.process_stereo(&mut rest);
    // 先読みの分（頭の `lag` フレーム）は、EQ を掛けた音が残る
    for (i, (o, d)) in rest[lag..].iter().zip(&dry[2000..]).enumerate() {
        assert!((o[0] - d[0].clamp(-1.0, 1.0)).abs() < 1e-6, "frame {i}");
    }
}

#[test]
fn output_eq_must_match_the_sample_rate() {
    use pikopiko::runtime::output::{profile, EqSettings};
    let (mut h, _m) = mixer(SR);
    let eq = EqSettings::new(profile::SMALL_SPEAKER, 48_000).unwrap();
    assert_eq!(h.set_output_eq(eq), Err(MixerError::SampleRateMismatch));
}

#[test]
fn tap_reports_peak_and_scope_of_the_final_output() {
    use pikopiko::mixer::SCOPE_LEN;
    let (mut h, mut m) = mixer(SR);
    // まだ何も出ていない
    assert_eq!(h.take_peak(), [0.0, 0.0]);
    let mut s = vec![1.0f32; 8];
    h.scope(&mut s);
    assert!(s.iter().all(|&x| x == 0.0));

    h.play(song("A o4 l4 cdef")).unwrap();
    let mut out = vec![[0.0f32; 2]; 3000];
    m.process_stereo(&mut out);
    let expect = out.iter().fold([0.0f32; 2], |a, f| {
        [a[0].max(f[0].abs()), a[1].max(f[1].abs())]
    });
    assert!(expect[0] > 0.0);
    assert_eq!(h.take_peak(), expect, "ピークは出した音の最大");
    assert_eq!(h.take_peak(), [0.0, 0.0], "読むと戻る");

    // 波形は、最後に出した音の左右の平均（古い順）
    let mut s = vec![0.0f32; 100];
    h.scope(&mut s);
    for (i, v) in s.iter().enumerate() {
        let f = out[out.len() - 100 + i];
        assert_eq!(*v, (f[0] + f[1]) * 0.5, "sample {i}");
    }
    // 長すぎる要求は、輪の長さまで（前は 0）
    let mut big = vec![9.0f32; SCOPE_LEN + 5];
    h.scope(&mut big);
    assert!(big[..5].iter().all(|&x| x == 0.0));
}

#[test]
fn tap_follows_the_master_volume() {
    let (mut h, mut m) = mixer(SR);
    h.set_master_volume(0.0).unwrap();
    h.play(song("A o4 l4 cdef")).unwrap();
    let mut out = vec![[0.0f32; 2]; 500];
    m.process_stereo(&mut out);
    assert_eq!(h.take_peak(), [0.0, 0.0], "全体の音量の後を見る");
}

#[test]
fn tap_stereo_scope_and_stream_read_in_order() {
    use pikopiko::mixer::STREAM_LEN;
    let (mut h, mut m) = mixer(SR);
    let start = h.tap_cursor();
    assert_eq!(start, 0);
    h.play(song("A o4 l4 cdef")).unwrap();
    let mut out = vec![[0.0f32; 2]; 3000];
    m.process_stereo(&mut out);
    assert_eq!(h.tap_cursor(), 3000);

    // 左右別の波形は、最後に出した音そのまま
    let (mut l, mut r) = (vec![0.0f32; 64], vec![0.0f32; 64]);
    h.scope_stereo(&mut l, &mut r);
    for i in 0..64 {
        let f = out[out.len() - 64 + i];
        assert_eq!((l[i], r[i]), (f[0], f[1]), "sample {i}");
    }

    // 音の流れは、通し番号から順に全サンプルを 1 回ずつ読める
    let (mut sl, mut sr) = (vec![0.0f32; 1000], vec![0.0f32; 1000]);
    let mut since = start;
    let mut got = Vec::new();
    loop {
        let rd = h.read_since(since, &mut sl, &mut sr);
        if rd.frames == 0 {
            break;
        }
        assert_eq!(rd.missed, 0);
        got.extend((0..rd.frames).map(|i| [sl[i], sr[i]]));
        since = rd.next;
    }
    assert_eq!(since, 3000);
    assert_eq!(got, out, "取りこぼしも重複もない");

    // 追いついていれば何も読まない
    let rd = h.read_since(since, &mut sl, &mut sr);
    assert_eq!((rd.frames, rd.next, rd.missed), (0, 3000, 0));

    // 遅れて輪から消えた分は missed に入る
    let mut big = vec![[0.0f32; 2]; STREAM_LEN * 2];
    m.process_stereo(&mut big);
    let rd = h.read_since(0, &mut sl, &mut sr);
    assert!(rd.missed > 0 && rd.frames == 1000);
    assert_eq!(rd.next, rd.missed + 1000);
}

#[test]
fn track_activity_follows_the_notes() {
    use pikopiko::player::TrackActivity;
    let (mut h, mut m) = mixer(SR);
    let id = h.play(song("A o4 l4 cdef\nB o3 l4 gggg")).unwrap();
    let mut t = [TrackActivity::default(); 8];
    // まだオーディオスレッドが処理していない間は 0
    let _ = h.track_activity(id, &mut t);
    let mut out = vec![[0.0f32; 2]; 400];
    m.process_stereo(&mut out);
    let n = h.track_activity(id, &mut t);
    assert_eq!(n, 2);
    assert!(t[0].sounding && t[0].note_ons >= 1);
    assert!(t[1].sounding && t[1].note_ons >= 1);
    assert_ne!(t[0].key, t[1].key);
    // 小さい出力先なら、その長さまで
    let mut one = [TrackActivity::default(); 1];
    assert_eq!(h.track_activity(id, &mut one), 1);
}

#[test]
fn track_activity_carries_chords_and_note_offs_through_the_mixer() {
    use pikopiko::player::TrackActivity;
    let (mut h, mut m) = mixer(SR);
    let id = h.play(song("A o4 l8 q4 cd")).unwrap();
    let mut t = [TrackActivity::default(); 1];
    let mut out = vec![[0.0f32; 2]; SR as usize / 3];
    m.process_stereo(&mut out);
    assert_eq!(h.track_activity(id, &mut t), 1);
    assert_eq!(t[0].chord_len, 1);
    assert_eq!(t[0].chord_pcs, 1 << 2, "d（1 つ目の c は終わった）");
    assert!(t[0].note_offs >= 1);
}

#[test]
fn output_latency_is_reported_by_the_output_side() {
    use std::time::Duration;
    let (h, m) = mixer(SR);
    assert_eq!(h.output_latency_frames(), 0);
    assert_eq!(h.output_latency_secs(), 0.0);
    // 25 ミリ秒 = 8kHz で 200 フレーム
    m.report_output_latency(Duration::from_millis(25));
    assert_eq!(h.output_latency_frames(), 200);
    assert!((h.output_latency_secs() - 0.025).abs() < 1e-6);
    // 1 秒を超える値は 1 秒に収める
    m.report_output_latency(Duration::from_secs(60));
    assert_eq!(h.output_latency_frames(), SR);
}

/// 大きな音を重ねても、ミキサーの最後のリミッターで上限（0.95）を超えない（以前は ±1 で切り詰めていた）。
#[test]
fn master_limiter_keeps_summed_sounds_under_the_ceiling() {
    let (mut h, mut m) = mixer(SR);
    for _ in 0..4 {
        h.play(song("#synth ay\nA v15 o3 c1")).unwrap();
    }
    let mut out = vec![[0.0f32; 2]; SR as usize / 2];
    m.process_stereo(&mut out);
    let peak = out
        .iter()
        .fold(0.0f32, |p, f| p.max(f[0].abs()).max(f[1].abs()));
    assert!(peak > 0.5, "{peak}");
    assert!(peak <= 0.951, "{peak}");
}

/// リミッターを外すと、先読みの遅れがなくなり ±1 で切り詰めるだけになる。
#[test]
fn master_limiter_can_be_turned_off() {
    let s = song("A o4 c4");
    let r = render_to_vec(&s, SR);
    let (mut h, mut m) = mixer(SR);
    h.set_master_limiter(false).unwrap();
    h.play(s).unwrap();
    let mut out = vec![[0.0f32; 2]; 500];
    m.process_stereo(&mut out);
    for i in 0..500 {
        assert_eq!(out[i][0], r[i][0].clamp(-1.0, 1.0), "frame {i}");
    }
}

/// ミキサーで鳴らす曲は、曲の側のリミッターを外して鳴らす（`va` の曲が、リミッターを外した `Player` と同じ音）。
#[cfg(feature = "va")]
#[test]
fn songs_play_without_their_own_limiter() {
    let src = "#synth va\nA t120 @3 o4 v15 l4 a b";
    let va = || Arc::new(pikopiko::synth::compile(src).0.unwrap());
    let mut p = pikopiko::synth::player(va(), SR);
    p.set_master_limiter(false);
    let mut want = vec![[0.0f32; 2]; 2000];
    p.render(&mut want);
    let (mut h, mut m) = mixer(SR);
    h.set_master_limiter(false).unwrap();
    h.play(va()).unwrap();
    let mut out = vec![[0.0f32; 2]; 2000];
    m.process_stereo(&mut out);
    for i in 0..2000 {
        assert!(
            (out[i][0] - want[i][0].clamp(-1.0, 1.0)).abs() < 1e-6,
            "frame {i}"
        );
    }
}

/// `Player::set_master_limiter(false)` は、効果音の割り込みの口を通して音源まで届く（届かないと、ミキサーで鳴らす曲の
/// リミッターが外れず、上限で抑えた音が混ざる）。
#[cfg(feature = "va")]
#[test]
fn player_turns_off_the_synth_limiter() {
    let src = "#synth va\n#bus all %fader=200\nA t120 @3 o3 v15 %bus=all %master=200 c1\nB t120 @3 o4 v15 %bus=all e1\nC t120 @3 o4 v15 %bus=all g1";
    let peak = |on: bool| {
        let mut p = pikopiko::synth::player(Arc::new(pikopiko::synth::compile(src).0.unwrap()), SR);
        p.set_master_limiter(on);
        let mut buf = vec![[0.0f32; 2]; 20_000];
        p.render(&mut buf);
        buf.iter().flatten().fold(0.0f32, |a, x| a.max(x.abs()))
    };
    let (on, off) = (peak(true), peak(false));
    assert!(on <= 0.951, "with the limiter: {on}");
    assert!(off > 0.97, "without the limiter: {off}");
}

/// 声のグループの上限：超えたら同じグループのいちばん古いものを止める。ほかのグループと、グループのない曲は止めない。
#[test]
fn voice_group_steals_the_oldest() {
    use pikopiko::mixer::{GroupId, PlayOptions};
    const STEPS: GroupId = GroupId(1);
    let (mut h, mut m) = mixer(SR);
    let s = song("A c1");
    let opts = PlayOptions::default().with_group(STEPS, 2);
    let bgm = h.play(s.clone()).unwrap();
    let other = h
        .play_with(
            pikopiko::synth::player(s.clone(), SR),
            PlayOptions::default().with_group(GroupId(2), 1),
        )
        .unwrap();
    let a = h
        .play_with(pikopiko::synth::player(s.clone(), SR), opts)
        .unwrap();
    let b = h
        .play_with(pikopiko::synth::player(s.clone(), SR), opts)
        .unwrap();
    // 下げきる前に次を鳴らしても、止めている途中のものは数えない
    let c = h
        .play_with(pikopiko::synth::player(s.clone(), SR), opts)
        .unwrap();
    let d = h
        .play_with(pikopiko::synth::player(s.clone(), SR), opts)
        .unwrap();
    let mut out = vec![[0.0f32; 2]; SR as usize / 10];
    m.process_stereo(&mut out);
    assert!(!h.is_playing(a));
    assert!(!h.is_playing(b));
    assert!(h.is_playing(c));
    assert!(h.is_playing(d));
    assert!(h.is_playing(bgm));
    assert!(h.is_playing(other));
    assert_eq!(h.active_count(), 4);
}

/// 鳴らし直し：同じ印の曲が鳴っていれば止めてから鳴らす。違う印・違うグループの同じ印は重ねる。
#[test]
fn restart_key_replaces_the_same_sound() {
    use pikopiko::mixer::{GroupId, PlayOptions};
    let (mut h, mut m) = mixer(SR);
    let s = song("A c1");
    let p = || pikopiko::synth::player(s.clone(), SR);
    let jump1 = h
        .play_with(p(), PlayOptions::default().with_restart(7))
        .unwrap();
    let coin = h
        .play_with(p(), PlayOptions::default().with_restart(8))
        .unwrap();
    let grouped = h
        .play_with(
            p(),
            PlayOptions::default()
                .with_group(GroupId(1), 0)
                .with_restart(7),
        )
        .unwrap();
    let jump2 = h
        .play_with(p(), PlayOptions::default().with_restart(7))
        .unwrap();
    let mut out = vec![[0.0f32; 2]; SR as usize / 10];
    m.process_stereo(&mut out);
    assert!(!h.is_playing(jump1));
    assert!(h.is_playing(jump2));
    assert!(h.is_playing(coin));
    assert!(h.is_playing(grouped));
}

/// 名前の印：同じ名前は同じ印（決まった FNV-1a）で、数の印と同じに鳴らし直す。
#[test]
fn restart_by_name() {
    use pikopiko::mixer::{restart_key, PlayOptions};
    // 64 ビットの FNV-1a の決まった値（版・環境によらない）
    assert_eq!(restart_key(""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(restart_key("a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(restart_key("jump"), restart_key("jump"));
    assert_ne!(restart_key("jump"), restart_key("coin"));
    assert_eq!(
        PlayOptions::default().with_restart_name("jump").restart,
        Some(restart_key("jump"))
    );
    let (mut h, mut m) = mixer(SR);
    let s = song("A c1");
    let p = || pikopiko::synth::player(s.clone(), SR);
    let jump1 = h
        .play_with(p(), PlayOptions::default().with_restart_name("jump"))
        .unwrap();
    let coin = h
        .play_with(p(), PlayOptions::default().with_restart_name("coin"))
        .unwrap();
    let jump2 = h
        .play_with(
            p(),
            PlayOptions::default().with_restart(restart_key("jump")),
        )
        .unwrap();
    let mut out = vec![[0.0f32; 2]; SR as usize / 10];
    m.process_stereo(&mut out);
    assert!(!h.is_playing(jump1));
    assert!(h.is_playing(jump2));
    assert!(h.is_playing(coin));
}

/// 奪うときは短いフェードで下げる（すぐ無音にしない）。`steal_fade` が 0 ならすぐ止める。
#[test]
fn stealing_fades_out_briefly() {
    use pikopiko::mixer::PlayOptions;
    use std::time::Duration;
    let s = song("A @1 o4 c1");
    let run = |fade: Duration| {
        let (mut h, mut m) = mixer(SR);
        let opts = PlayOptions::default().with_restart(1).with_steal_fade(fade);
        h.play_with(pikopiko::synth::player(s.clone(), SR), opts)
            .unwrap();
        let mut warm = vec![[0.0f32; 2]; 400];
        m.process_stereo(&mut warm);
        // 2 つ目は音量 0 で鳴らし、1 つ目の消え方だけを聞く
        let mut p = pikopiko::synth::player(s.clone(), SR);
        p.handle(Command::SetVolume(0.0));
        h.play_with(p, opts).unwrap();
        let mut out = vec![[0.0f32; 2]; 400];
        m.process_stereo(&mut out);
        out
    };
    let d = limiter_latency_frames(SR) as usize;
    let faded = run(Duration::from_millis(5));
    let cut = run(Duration::ZERO);
    // 5 ms（40 フレーム）の間は音が残り、その後は無音
    assert!(faded[d..d + 30].iter().any(|f| f[0].abs() > 0.01));
    assert!(faded[d + 45..].iter().all(|f| f[0] == 0.0));
    assert!(cut[d + 1..].iter().all(|f| f[0] == 0.0));
}

/// 待ち行列を通しても、取り出す長さがばらばらでも、直接 `process_stereo` で引いた音と同じ並びになる。
/// 足りないときは残りを無音で埋め、取り出せた数を返す。
#[test]
fn frame_ring_keeps_the_mixer_output_in_order() {
    use pikopiko::mixer::FrameRing;
    let s = song("#synth ay\nA t200 l8 cdefgab>c");
    let (mut h1, mut m1) = mixer(SR);
    h1.play(s.clone()).unwrap();
    let mut direct = vec![[0.0f32; 2]; 3_000];
    m1.process_stereo(&mut direct);

    let (mut h2, mut m2) = mixer(SR);
    h2.play(s).unwrap();
    let mut ring = FrameRing::new(500);
    let mut got: Vec<[f32; 2]> = Vec::new();
    // ゲームは 133 フレームずつ作り（目標 400）、鳴らす側は 128 と 96 を交互に引く
    let mut step = 0;
    while got.len() < direct.len() {
        assert!(ring.top_up(&mut m2, 400) <= 400);
        assert!(ring.len() <= ring.capacity());
        if step % 2 == 0 {
            let (mut l, mut r) = ([0.0f32; 128], [0.0f32; 128]);
            let n = ring.pop_planar(&mut l, &mut r);
            assert_eq!(n, 128);
            got.extend((0..n).map(|i| [l[i], r[i]]));
        } else {
            let mut inter = [0.0f32; 192];
            let n = ring.pop_interleaved(&mut inter);
            assert_eq!(n, 96);
            got.extend((0..n).map(|i| [inter[2 * i], inter[2 * i + 1]]));
        }
        step += 1;
    }
    assert_eq!(&got[..direct.len()], &direct[..]);

    // 足りないとき：溜まっている分だけ返し、残りは 0
    ring.clear();
    assert_eq!(ring.push(&[[0.5, -0.5]; 3]), 3);
    let (mut l, mut r) = ([9.0f32; 8], [9.0f32; 8]);
    assert_eq!(ring.pop_planar(&mut l, &mut r), 3);
    assert_eq!(l, [0.5, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0]);
    assert_eq!(r, [-0.5, -0.5, -0.5, 0.0, 0.0, 0.0, 0.0, 0.0]);
    assert!(ring.is_empty());
    // 空きを超えて溜めようとした分は捨てる
    assert_eq!(ring.push(&[[0.0, 0.0]; 600]), 500);
    assert_eq!(ring.free(), 0);
    assert_eq!(ring.fill_from(&mut m2, 10), 0);
}
