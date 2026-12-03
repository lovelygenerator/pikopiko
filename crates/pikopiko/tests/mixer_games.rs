//! ゲームの音を 1 つのミキサーで鳴らすための機能：クリップ（作っておいた音）、バス、曲の切り替え、先読み。
#![cfg(feature = "mixer")]
use std::sync::Arc;
use std::time::{Duration, Instant};

use pikopiko::mixer::{
    BusId, Clip, ClipOptions, Mixer, MixerError, MixerHandle, PlayOptions, SoundId, SwitchAt,
    SwitchOptions, MAX_CLIPS,
};
use pikopiko::text::InLang;
use pikopiko::{compile, render_to_vec, Command};

const SR: u32 = 8_000;

/// 最後のリミッターを外したミキサー。ここでは混ぜ方・時刻をサンプル単位で比べるので、リミッターの先読みの
/// 遅れ（`limiter_latency_frames`）を入れない（リミッターは `tests/integration/mixer.rs` が見張る）。
fn mixer(sr: u32) -> (MixerHandle, Mixer) {
    let (mut h, m) = pikopiko::mixer::mixer(sr);
    h.set_master_limiter(false).unwrap();
    (h, m)
}

fn song(src: &str) -> Arc<pikopiko::Song> {
    Arc::new(compile(src).unwrap())
}

fn player(src: &str) -> pikopiko::Player {
    pikopiko::synth::player(song(src), SR)
}

fn run(m: &mut Mixer, frames: usize) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0f32; 2]; frames];
    m.process_stereo(&mut out);
    out
}

/// 決まった値が続く音（効果音の代わり）。
fn dc(value: f32, frames: usize) -> Clip {
    Clip::new(vec![[value, value]; frames], SR)
}

fn ramp(frames: usize) -> Clip {
    Clip::new(
        (0..frames)
            .map(|i| [i as f32 / 1000.0, -(i as f32) / 1000.0])
            .collect::<Vec<_>>(),
        SR,
    )
}

#[test]
fn a_clip_plays_as_it_is_and_is_returned_when_done() {
    let (mut h, mut m) = mixer(SR);
    let clip = ramp(100);
    h.play_clip(&clip, ClipOptions::default()).unwrap();
    let out = run(&mut m, 150);
    for (i, f) in out.iter().enumerate().take(100) {
        assert_eq!(*f, clip.frames()[i], "frame {i}");
    }
    assert!(out[100..].iter().all(|f| *f == [0.0, 0.0]));
    assert_eq!(m.sounding_clips(), 0);
    // 戻ってきた音は呼び出し側で手放す（元の `Clip` だけが持っている）
    h.collect_garbage();
    assert_eq!(
        Arc::strong_count(&Arc::<[[f32; 2]]>::from(clip.frames())),
        1
    );
}

#[test]
fn clip_volume_and_equal_power_pan() {
    let (mut h, mut m) = mixer(SR);
    let clip = dc(0.4, 10);
    h.play_clip(
        &clip,
        ClipOptions {
            volume: 0.5,
            pan: -1.0,
            ..Default::default()
        },
    )
    .unwrap();
    let out = run(&mut m, 10);
    // 等パワー：寄せきると寄せた側が √2 倍、反対側が 0
    assert!(
        (out[0][0] - 0.2 * std::f32::consts::SQRT_2).abs() < 1e-6 && out[0][1] == 0.0,
        "{:?}",
        out[0]
    );

    let (mut h, mut m) = mixer(SR);
    h.play_clip(
        &clip,
        ClipOptions {
            pan: 0.5,
            ..Default::default()
        },
    )
    .unwrap();
    let out = run(&mut m, 10);
    // 等パワー：右へ寄せても左右の 2 乗の和は中央と同じ（0.4² × 2）
    let (l, r) = (out[0][0], out[0][1]);
    assert!(l < 0.4 && r > 0.4, "{l} {r}");
    assert!((l * l + r * r - 0.32).abs() < 1e-5, "{l} {r}");

    // ステレオの広がりの成分（左右が逆の音）は、バランス方式：右へ寄せると左だけが下がる
    let wide = Clip::new(vec![[0.4, -0.4]; 10], SR);
    let (mut h, mut m) = mixer(SR);
    h.play_clip(
        &wide,
        ClipOptions {
            pan: 0.5,
            ..Default::default()
        },
    )
    .unwrap();
    let out = run(&mut m, 10);
    assert!((out[0][0] - 0.2).abs() < 1e-6 && (out[0][1] + 0.4).abs() < 1e-6);
}

#[test]
fn clip_rate_changes_speed_and_sample_rate_is_matched() {
    let (mut h, mut m) = mixer(SR);
    let clip = ramp(100);
    h.play_clip(
        &clip,
        ClipOptions {
            rate: 2.0,
            ..Default::default()
        },
    )
    .unwrap();
    let out = run(&mut m, 60);
    for (i, f) in out.iter().enumerate().take(50) {
        assert_eq!(*f, clip.frames()[i * 2], "frame {i}");
    }
    assert!(out[50..].iter().all(|f| *f == [0.0, 0.0]));

    // 半分のレートの音は、間を補間して倍の長さで鳴る
    let (mut h, mut m) = mixer(SR);
    let half = Clip::new(clip.frames().to_vec(), SR / 2);
    h.play_clip(&half, ClipOptions::default()).unwrap();
    let out = run(&mut m, 10);
    assert!((out[1][0] - 0.0005).abs() < 1e-6, "{:?}", out[1]);
    assert!((out[2][0] - 0.001).abs() < 1e-6);
}

#[test]
fn looping_clip_repeats_until_stopped_with_a_fade() {
    let (mut h, mut m) = mixer(SR);
    let clip = dc(0.5, 10);
    let id = h
        .play_clip(
            &clip,
            ClipOptions {
                looping: true,
                ..Default::default()
            },
        )
        .unwrap();
    let out = run(&mut m, 100);
    assert!(out.iter().all(|f| f[0] == 0.5));
    h.stop_clip(id, Duration::from_millis(10)).unwrap(); // 80 フレーム
    let out = run(&mut m, 100);
    assert!(out[0][0] < 0.5 && out[40][0] > 0.1 && out[40][0] < 0.4);
    assert!(out[85..].iter().all(|f| f[0] == 0.0));
    assert_eq!(m.sounding_clips(), 0);
}

#[test]
fn a_full_clip_pool_replaces_the_oldest_clip_of_the_same_bus() {
    let (mut h, mut m) = mixer(SR);
    let low = dc(0.001, 1000);
    let marker = dc(0.5, 1000);
    // 最初の 1 本だけ別のバスに置き、残りを MAIN で埋める
    h.play_clip(
        &marker,
        ClipOptions {
            bus: BusId(3),
            looping: true,
            ..Default::default()
        },
    )
    .unwrap();
    for _ in 1..MAX_CLIPS {
        h.play_clip(
            &low,
            ClipOptions {
                looping: true,
                ..Default::default()
            },
        )
        .unwrap();
    }
    run(&mut m, 10);
    assert_eq!(m.sounding_clips(), MAX_CLIPS);
    // 満杯で MAIN に鳴らすと、MAIN のいちばん古いものが消える（別のバスの古いものは残る）
    h.play_clip(&low, ClipOptions::default()).unwrap();
    run(&mut m, 10);
    assert_eq!(m.sounding_clips(), MAX_CLIPS + 1); // 1 本は短く消している途中
    let out = run(&mut m, 100);
    assert_eq!(m.sounding_clips(), MAX_CLIPS);
    let expect = 0.5 + 0.001 * (MAX_CLIPS - 1) as f32;
    assert!((out[99][0] - expect).abs() < 1e-4, "{}", out[99][0]);
}

#[test]
fn bus_volume_scales_everything_on_the_bus() {
    const SFX: BusId = BusId(2);
    let (mut h, mut m) = mixer(SR);
    let clip = dc(0.4, 1000);
    h.play_clip(
        &clip,
        ClipOptions {
            bus: SFX,
            ..Default::default()
        },
    )
    .unwrap();
    h.play_clip(&clip, ClipOptions::default()).unwrap();
    h.set_bus_volume(SFX, 0.5, Duration::ZERO).unwrap();
    let out = run(&mut m, 10);
    assert!((out[0][0] - 0.6).abs() < 1e-6, "{:?}", out[0]);
    // フェードは直線
    h.set_bus_volume(SFX, 0.0, Duration::from_millis(10))
        .unwrap(); // 80 フレーム
    let out = run(&mut m, 100);
    assert!(
        (out[39][0] - (0.4 + 0.2 * 0.5)).abs() < 0.01,
        "{}",
        out[39][0]
    );
    assert!((out[90][0] - 0.4).abs() < 1e-6);
    assert_eq!(
        h.set_bus_volume(BusId(8), 1.0, Duration::ZERO),
        Err(MixerError::NoSuchBus)
    );
}

#[test]
fn a_paused_bus_keeps_its_position_and_resumes() {
    const MUSIC: BusId = BusId(1);
    let (mut h, mut m) = mixer(SR);
    let p = player("A l8 * cdefgab>c<");
    let id = h
        .play_with(
            p,
            PlayOptions {
                bus: MUSIC,
                ..Default::default()
            },
        )
        .unwrap();
    run(&mut m, 1000);
    let before = h.position(id).unwrap();
    h.pause_bus(MUSIC, Duration::ZERO).unwrap();
    let out = run(&mut m, 2000);
    assert!(out.iter().all(|f| *f == [0.0, 0.0]));
    assert_eq!(h.position(id), Some(before));
    h.resume_bus(MUSIC, Duration::ZERO).unwrap();
    let out = run(&mut m, 1000);
    assert!(out.iter().any(|f| f[0] != 0.0));
    assert!(h.position(id).unwrap() > before);
    // バスを止めると、曲もクリップも取り除かれる
    h.play_clip(
        &dc(0.1, 10_000),
        ClipOptions {
            bus: MUSIC,
            ..Default::default()
        },
    )
    .unwrap();
    h.stop_bus(MUSIC, Duration::from_millis(5)).unwrap();
    run(&mut m, 100);
    assert!(!h.is_playing(id));
    assert_eq!(m.sounding_clips(), 0);
}

#[test]
fn play_uses_the_synth_the_song_chose() {
    // `play` は曲が選んだ音源で鳴らす（`render_to_vec` と同じ音）
    let s = song("#synth ay\nA o5 c4 e4");
    let expect = render_to_vec(&s, SR);
    let (mut h, mut m) = mixer(SR);
    h.play(s).unwrap();
    let out = run(&mut m, 2000);
    for i in 0..2000 {
        assert!(
            (out[i][0] - expect[i][0].clamp(-1.0, 1.0)).abs() < 1e-6,
            "frame {i}"
        );
    }
}

#[cfg(feature = "va")]
#[test]
fn play_uses_extension_synths_too() {
    let (s, _) = pikopiko::synth::compile("#synth va\nA o4 c4 e4");
    let s = Arc::new(s.unwrap());
    let expect = pikopiko::synth::render(&s, SR, 0);
    let (mut h, mut m) = mixer(SR);
    h.play(s).unwrap();
    let out = run(&mut m, 2000);
    for i in 0..2000 {
        assert!(
            (out[i][0] - expect[i][0].clamp(-1.0, 1.0)).abs() < 1e-6,
            "frame {i}"
        );
    }
}

fn first_sound(out: &[[f32; 2]]) -> Option<usize> {
    out.iter().position(|f| f[0] != 0.0 || f[1] != 0.0)
}

#[test]
fn switch_at_the_next_bar_starts_on_the_bar() {
    // t120・4/4：1 小節 = 2 秒 = 16000 フレーム
    let (mut h, mut m) = mixer(SR);
    let mut p = player("A t120 * r1");
    p.handle(Command::SetLooping(true));
    let from = h.play_player(p).unwrap();
    // 鳴らすのは前の曲の 0.5 秒あたり（小節の途中）
    run(&mut m, 4000);
    let to = h
        .switch(
            from,
            player("A t120 o5 c1"),
            SwitchOptions {
                at: SwitchAt::NextBar,
                ..Default::default()
            },
        )
        .unwrap();
    let out = run(&mut m, 16_000);
    let start = first_sound(&out).expect("次の曲が鳴っていない");
    // 4000 フレーム済みなので、残り 12000 フレームで小節の頭
    assert!((start as i64 - 12_000).abs() <= 1, "{start}");
    run(&mut m, 10);
    assert!(!h.is_playing(from));
    assert!(h.is_playing(to));
}

#[test]
fn switch_at_the_next_bar_inside_a_longer_song_and_at_the_end_of_a_one_shot() {
    // 2 小節の曲の 1 小節目の途中から：2 小節目の頭（16000 フレーム）で切り替わる
    let (mut h, mut m) = mixer(SR);
    let mut p = player("A t120 * r1 r1");
    p.handle(Command::SetLooping(true));
    let from = h.play_player(p).unwrap();
    run(&mut m, 4000);
    h.switch(
        from,
        player("A t120 o5 c1"),
        SwitchOptions {
            at: SwitchAt::NextBar,
            ..Default::default()
        },
    )
    .unwrap();
    let out = run(&mut m, 16_000);
    let start = first_sound(&out).expect("次の曲が鳴っていない");
    assert!((start as i64 - 12_000).abs() <= 1, "{start}");

    // ループしない曲が小節の頭で終わるとき：終わったところで切り替わる
    let (mut h, mut m) = mixer(SR);
    let from = h.play_player(player("A t120 r1")).unwrap();
    run(&mut m, 4000);
    h.switch(
        from,
        player("A t120 o5 c1"),
        SwitchOptions {
            at: SwitchAt::NextBar,
            ..Default::default()
        },
    )
    .unwrap();
    let out = run(&mut m, 16_000);
    let start = first_sound(&out).expect("次の曲が鳴っていない");
    assert!((start as i64 - 12_000).abs() <= 1, "{start}");
}

#[test]
fn switch_now_crossfades() {
    let (mut h, mut m) = mixer(SR);
    let from = h.play_player(player("A t120 * o4 c1")).unwrap();
    run(&mut m, 100);
    let to = h
        .switch(
            from,
            player("A t120 * o5 c1"),
            SwitchOptions {
                fade: Duration::from_millis(100),
                ..Default::default()
            },
        )
        .unwrap();
    run(&mut m, 2000);
    assert!(!h.is_playing(from));
    assert!(h.is_playing(to));
    assert_eq!(
        h.switch(from, player("A c1"), SwitchOptions::default()),
        Err(MixerError::NotPlaying)
    );
}

/// 先読みのスレッドが `frames` フレーム以上溜めるのを待つ（テストで溜まり具合を揃えるため）。
fn wait_buffered(h: &mut MixerHandle, id: SoundId, frames: usize) {
    let need = Duration::from_secs_f64(frames as f64 / SR as f64);
    let t = Instant::now();
    while h.lookahead(id).unwrap_or_default() < need {
        assert!(t.elapsed() < Duration::from_secs(10), "先読みが溜まらない");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn lookahead_sounds_the_same_and_reports_the_heard_position() {
    let src = "#synth ay\nA t150 l16 * cdefgab>c<\nB @1 o3 l8 [c g]4";
    let (mut h1, mut m1) = mixer(SR);
    let (mut h2, mut m2) = mixer(SR);
    let mut p1 = player(src);
    p1.handle(Command::SetLooping(true));
    let mut p2 = player(src);
    p2.handle(Command::SetLooping(true));
    let a = h1.play_player(p1).unwrap();
    let b = h2
        .play_with(
            p2,
            PlayOptions {
                lookahead: Duration::from_millis(200),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(h1.lookahead(a), Some(Duration::ZERO));
    wait_buffered(&mut h2, b, 1600);
    for block in 0..60 {
        wait_buffered(&mut h2, b, 512);
        let o1 = run(&mut m1, 512);
        let o2 = run(&mut m2, 512);
        assert_eq!(o1, o2, "block {block}");
        // 先読みしていても、位置は聞こえている音（先読みしない曲と同じ）
        assert_eq!(h1.position(a), h2.position(b), "block {block}");
    }
    assert_eq!(h2.lookahead_underruns(b), Some(0));
    assert_eq!(h1.lookahead_underruns(a), Some(0));
}

#[test]
fn lookahead_delays_player_commands_but_not_volume() {
    let (mut h, mut m) = mixer(SR);
    let mut p = player("A * o4 c1");
    p.handle(Command::SetLooping(true));
    let id = h
        .play_with(
            p,
            PlayOptions {
                lookahead: Duration::from_millis(250), // 2000 フレーム
                ..Default::default()
            },
        )
        .unwrap();
    wait_buffered(&mut h, id, 2000);
    run(&mut m, 512);
    wait_buffered(&mut h, id, 2000);
    let delay = h.lookahead(id).unwrap();
    assert!(delay >= Duration::from_millis(250), "{delay:?}");
    // ミュートは溜めた分のあとで効く
    h.send(
        id,
        Command::SetMute {
            track: 0,
            muted: true,
        },
    )
    .unwrap();
    let mut out = Vec::new();
    for _ in 0..8 {
        wait_buffered(&mut h, id, 512);
        out.extend(run(&mut m, 512));
    }
    let silent_from = out
        .windows(64)
        .position(|w| w.iter().all(|f| *f == [0.0, 0.0]))
        .expect("ミュートが効いていない");
    assert!(silent_from >= 1500, "{silent_from}");
    // 曲ごとの音量はすぐ効く
    let (mut h, mut m) = mixer(SR);
    let mut p = player("A * o4 c1");
    p.handle(Command::SetLooping(true));
    let id = h
        .play_with(
            p,
            PlayOptions {
                lookahead: Duration::from_millis(250),
                ..Default::default()
            },
        )
        .unwrap();
    wait_buffered(&mut h, id, 2000);
    run(&mut m, 512);
    h.fade_to(id, 0.0, Duration::ZERO).unwrap();
    let out = run(&mut m, 512);
    assert!(out.iter().all(|f| *f == [0.0, 0.0]));
}

#[test]
fn lookahead_length_can_change_only_for_lookahead_sounds() {
    let (mut h, mut m) = mixer(SR);
    let plain = h.play_player(player("A c1")).unwrap();
    assert_eq!(
        h.set_lookahead(plain, Duration::from_millis(100)),
        Err(MixerError::NotLookahead)
    );
    let la = h
        .play_with(
            player("A c1"),
            PlayOptions {
                lookahead: Duration::from_millis(100),
                ..Default::default()
            },
        )
        .unwrap();
    // 短すぎる値は最短（50 ms、8000 Hz で 400 フレーム）に引き上げる
    h.set_lookahead(la, Duration::from_millis(10)).unwrap();
    wait_buffered(&mut h, la, 400);
    h.set_lookahead(la, Duration::from_millis(500)).unwrap();
    wait_buffered(&mut h, la, 3900);
    run(&mut m, 10);
    h.stop(la).unwrap();
    run(&mut m, 10);
    assert!(!h.is_playing(la));
    assert_eq!(h.lookahead(la), None);
}

#[test]
fn a_lookahead_song_ends_and_is_removed() {
    let (mut h, mut m) = mixer(SR);
    let s = song("A c8");
    let expect = render_to_vec(&s, SR);
    let id = h
        .play_with(
            pikopiko::synth::player(s, SR),
            PlayOptions {
                lookahead: Duration::from_millis(100),
                ..Default::default()
            },
        )
        .unwrap();
    // 曲が溜める長さより短いときも、作り終えたら鳴らし始める
    let t = Instant::now();
    loop {
        let out = run(&mut m, 256);
        if first_sound(&out).is_some() {
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(1));
    }
    for _ in 0..40 {
        run(&mut m, 256);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!h.is_playing(id), "{} frames", expect.len());
    assert_eq!(h.lookahead_underruns(id), None);
}

#[test]
fn new_errors_have_texts_in_every_language() {
    for e in [
        MixerError::NoSuchBus,
        MixerError::NotLookahead,
        MixerError::NoSuchOut,
    ] {
        let en = InLang(&e, "en").to_string();
        let ja = InLang(&e, "ja").to_string();
        assert!(!en.is_empty() && en.is_ascii(), "{en}");
        assert!(!ja.is_ascii(), "{ja}");
    }
}

/// 曲の出口（`#out`）のある `va` の曲。ドラムを出口 `drums` へ送る。
#[cfg(feature = "va")]
const OUT_SONG: &str = "#synth va\n#out drums %comp=60\nA t120 @5 %bus=drums o2 l8 c c c c c c c c\nB t120 @3 o4 l2 v12 e g";

#[cfg(feature = "va")]
fn va_song() -> Arc<pikopiko::Song> {
    Arc::new(pikopiko::synth::compile(OUT_SONG).0.unwrap())
}

#[cfg(feature = "va")]
fn energy(v: &[[f32; 2]]) -> f32 {
    v.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum()
}

/// 出口をほかのバスへ出しても、バスの音量が等倍なら、つながないときと同じ音になる。出口のバスを下げると、
/// 出口の音だけが消え、曲の全体の音（`Player::render_outs` の全体の音）が残る。
#[cfg(feature = "va")]
#[test]
fn song_out_goes_to_its_own_bus() {
    let n = 8000;
    let (mut h, mut m) = mixer(SR);
    h.play(va_song()).unwrap();
    let whole = run(&mut m, n);

    let (mut h, mut m) = mixer(SR);
    let id = h.play(va_song()).unwrap();
    h.route_out(id, "drums", Some(BusId(2))).unwrap();
    let routed = run(&mut m, n);
    for i in 0..n {
        for c in 0..2 {
            assert!((routed[i][c] - whole[i][c]).abs() < 1e-4, "frame {i}");
        }
    }

    let (mut h, mut m) = mixer(SR);
    let id = h.play(va_song()).unwrap();
    h.route_out(id, "drums", Some(BusId(2))).unwrap();
    h.set_bus_volume(BusId(2), 0.0, Duration::ZERO).unwrap();
    let without = run(&mut m, n);
    let mut p = pikopiko::synth::player(va_song(), SR);
    p.set_master_limiter(false);
    assert!(p.route_out(0, true));
    let mut main = vec![[0.0f32; 2]; n];
    let mut outs = vec![[0.0f32; 2]; n];
    p.render_outs(&mut main, &mut outs);
    for i in 0..n {
        for c in 0..2 {
            assert!(
                (without[i][c] - main[i][c].clamp(-1.0, 1.0)).abs() < 1e-6,
                "frame {i}"
            );
        }
    }
    assert!(energy(&without) < energy(&whole) * 0.9);
}

/// 一時停止したバスへ出した出口の音は鳴らず、曲（曲のバス）は進み続ける。
#[cfg(feature = "va")]
#[test]
fn paused_out_bus_silences_only_the_out() {
    let n = 8000;
    let (mut h, mut m) = mixer(SR);
    let id = h.play(va_song()).unwrap();
    h.route_out(id, "drums", Some(BusId(3))).unwrap();
    h.pause_bus(BusId(3), Duration::ZERO).unwrap();
    let paused = run(&mut m, n);
    let (mut h, mut m) = mixer(SR);
    let id = h.play(va_song()).unwrap();
    h.route_out(id, "drums", Some(BusId(3))).unwrap();
    h.set_bus_volume(BusId(3), 0.0, Duration::ZERO).unwrap();
    let muted = run(&mut m, n);
    assert_eq!(paused, muted);
    assert!(h.position(id).unwrap() > 0);
}

/// 先読みしている曲でも、出口の音は同じに分かれる（つなぐ指示は溜めた分だけ遅れるので、鳴らす前につなぐ）。
#[cfg(feature = "va")]
#[test]
fn song_out_with_lookahead_sounds_the_same() {
    let (mut h1, mut m1) = mixer(SR);
    let (mut h2, mut m2) = mixer(SR);
    let a = h1.play(va_song()).unwrap();
    h1.route_out(a, "drums", Some(BusId(1))).unwrap();
    h1.set_bus_volume(BusId(1), 0.5, Duration::ZERO).unwrap();
    let b = h2
        .play_with(
            pikopiko::synth::player(va_song(), SR),
            PlayOptions {
                lookahead: Duration::from_millis(200),
                ..Default::default()
            },
        )
        .unwrap();
    h2.route_out(b, "drums", Some(BusId(1))).unwrap();
    h2.set_bus_volume(BusId(1), 0.5, Duration::ZERO).unwrap();
    wait_buffered(&mut h2, b, 1600);
    // 先読みのスレッドは、つなぐ指示より前に溜めた分を、つながないまま作っている。溜めた分を流してから比べる
    let mut o1 = Vec::new();
    let mut o2 = Vec::new();
    for _ in 0..12 {
        wait_buffered(&mut h2, b, 512);
        o1.extend(run(&mut m1, 512));
        o2.extend(run(&mut m2, 512));
    }
    assert_eq!(h2.lookahead_underruns(b), Some(0));
    // 先頭の溜めた分（最大 200ms = 1600 フレーム）より後は同じ音
    let skip = 2048;
    for i in skip..o1.len() {
        for c in 0..2 {
            assert!((o1[i][c] - o2[i][c]).abs() < 1e-5, "frame {i}");
        }
    }
}

/// 出口の名前がない・バスの番号が範囲の外・鳴っていない曲は、誤りを返す。
#[test]
fn route_out_errors() {
    let (mut h, mut m) = mixer(SR);
    let id = h.play(song("A c")).unwrap();
    assert_eq!(h.route_out(id, "drums", None), Err(MixerError::NoSuchOut));
    assert_eq!(
        h.route_out(id, "drums", Some(BusId(200))),
        Err(MixerError::NoSuchBus)
    );
    h.stop(id).unwrap();
    run(&mut m, 16);
    assert_eq!(h.route_out(id, "drums", None), Err(MixerError::NotPlaying));
}
