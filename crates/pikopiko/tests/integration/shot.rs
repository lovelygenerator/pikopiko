//! ショット（`@shot 名前 = 音源 MML` と `!名前`）。

use std::sync::Arc;

use pikopiko::compiler::include::Sources;
use pikopiko::{
    compile, compile_with, compile_with_diagnostics, export::binary, render_to_vec, Command,
    CompileOptions, EventKind, Player,
};

fn peak(pcm: &[[f32; 2]]) -> f32 {
    pcm.iter()
        .map(|f| f[0].abs().max(f[1].abs()))
        .fold(0.0, f32::max)
}

fn energy(pcm: &[[f32; 2]]) -> f64 {
    pcm.iter().map(|f| (f[0] as f64).powi(2)).sum()
}

#[test]
fn definition_and_trigger_become_events() {
    let song = compile("@shot hit = basic @1 o4 c16\nA v9 c4 !hit c4 !hit,3 [!hit r4]2").unwrap();
    assert_eq!(song.shots.len(), 1);
    assert_eq!(song.shots[0].name, "hit");
    assert!(!song.shots[0].duck);
    assert_eq!(song.shots[0].song.synth.name, "basic");
    let shots: Vec<(u64, u8)> = song
        .events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Shot { id: 0, vel } => Some((e.tick, vel)),
            _ => None,
        })
        .collect();
    let q = pikopiko::PPQ as u64;
    // 時間は進めない（`!hit` は直前の音符の後の位置）。音量は省略するとトラックの `v`
    assert_eq!(shots, vec![(q, 9), (2 * q, 3), (2 * q, 9), (3 * q, 9)]);
    assert_eq!(song.length_ticks, 4 * q);
}

#[test]
fn shot_is_mixed_on_top_of_the_song() {
    // トラックは休符だけなので、聞こえるのはショットだけ
    let with = render_to_vec(
        &compile("@shot hit = basic @1 o4 c8\nA r4 !hit r4").unwrap(),
        48_000,
    );
    let without = render_to_vec(&compile("A r4 r4").unwrap(), 48_000);
    assert_eq!(peak(&without), 0.0);
    assert!(peak(&with) > 0.05);
    // 鳴り始めは 4 分音符の後（t120 で 0.5 秒）
    let first = with.iter().position(|f| f[0] != 0.0).unwrap();
    assert!((24_000..24_100).contains(&first), "{first}");
}

#[test]
fn volume_scales_the_shot() {
    let loud = render_to_vec(
        &compile("@shot h = basic @1 o4 c8\nA !h,15 r4").unwrap(),
        48_000,
    );
    let soft = render_to_vec(
        &compile("@shot h = basic @1 o4 c8\nA !h,5 r4").unwrap(),
        48_000,
    );
    let ratio = energy(&soft) / energy(&loud);
    assert!((ratio - (1.0f64 / 3.0).powi(2)).abs() < 0.01, "{ratio}");
}

#[test]
fn shot_follows_track_mute() {
    let song = Arc::new(compile("@shot h = basic @1 o4 c8\nA !h r4\nB r4").unwrap());
    let mut p = Player::new(song.clone(), 48_000);
    p.handle(Command::SetMute {
        track: 0,
        muted: true,
    });
    let mut buf = vec![[0.0f32; 2]; 24_000];
    p.render(&mut buf);
    assert_eq!(peak(&buf), 0.0);
    // ほかのトラックのソロでも鳴らない
    let mut p = Player::new(song, 48_000);
    p.handle(Command::SetSolo(Some(1)));
    p.render(&mut buf);
    assert_eq!(peak(&buf), 0.0);
}

#[test]
fn song_waits_for_the_shot_to_finish() {
    // 曲は 8 分音符で終わるが、ショットは 2 分音符の長さ
    let pcm = render_to_vec(
        &compile("@shot long = basic @1 o4 c2\nA !long c8").unwrap(),
        48_000,
    );
    assert!(pcm.len() >= 48_000, "{}", pcm.len());
}

#[test]
fn seek_and_stop_cut_shots() {
    let song = Arc::new(compile("@shot long = basic @1 o4 c1\nA !long r1 r1").unwrap());
    let mut p = Player::new(song, 48_000);
    let mut buf = vec![[0.0f32; 2]; 4800];
    p.render(&mut buf);
    assert!(peak(&buf) > 0.0);
    p.handle(Command::Seek(pikopiko::PPQ as u64 * 4));
    p.render(&mut buf);
    assert_eq!(peak(&buf), 0.0);
}

#[test]
fn at_most_eight_shots_sound_together() {
    // 同じ位置で 12 回鳴らしても、重なるのは 8 つ（古いものから消える）
    let one = render_to_vec(
        &compile("@shot h = basic @1 o4 c4\nA !h,2 r4").unwrap(),
        48_000,
    );
    let many = render_to_vec(
        &compile("@shot h = basic @1 o4 c4\nA [!h,2]12 r4").unwrap(),
        48_000,
    );
    let ratio = (energy(&many) / energy(&one)).sqrt();
    assert!(ratio < 8.5 && ratio > 7.0, "{ratio}");
}

#[test]
fn shot_uses_the_song_tempo_unless_it_has_its_own() {
    let song = compile("@shot a = basic o4 c4\n@shot b = basic t60 o4 c4\nA t240 !a !b c").unwrap();
    let secs = |i: usize| {
        let s = &song.shots[i].song;
        pikopiko::report::info::ticks_to_secs(s, s.length_ticks)
    };
    assert!((secs(0) - 0.25).abs() < 1e-9);
    assert!((secs(1) - 1.0).abs() < 1e-9);
}

#[test]
fn shot_body_can_use_song_definitions() {
    let (song, diags) = compile_with_diagnostics(
        "$riff = l16 c e g\n@env fall = 15 10 5 0\n@shot s = basic @env fall $riff\nA !s c",
    );
    assert!(diags.is_empty(), "{diags:?}");
    assert!(song.is_some());
}

#[test]
fn shots_can_be_shared_with_include() {
    let lib = Sources::new([("drums.mml", "@shot kick = basic @1 o2 c8")]);
    let opts = CompileOptions {
        include: Some(&lib),
        ..Default::default()
    };
    let (song, diags) = compile_with("#include \"drums.mml\"\nA !kick c", &opts);
    assert!(diags.is_empty(), "{diags:?}");
    assert_eq!(song.unwrap().shots[0].name, "kick");
    // 読み込んだショットは、使わなくても知らせない
    let (_, diags) = compile_with("#include \"drums.mml\"\nA c", &opts);
    assert!(diags.is_empty(), "{diags:?}");
}

#[test]
fn diagnostics() {
    let code = |src: &str| -> Vec<&'static str> {
        compile_with_diagnostics(src)
            .1
            .iter()
            .map(|d| d.code)
            .collect()
    };
    assert_eq!(code("@shot = basic c\nA c"), ["E0230"]);
    assert_eq!(code("@shot Big = basic c\nA c"), ["E0230"]);
    assert_eq!(code("@shot h basic c\nA c"), ["E0230"]);
    assert_eq!(code("@shot h =\nA c"), ["E0230"]);
    assert_eq!(code("A ! c"), ["E0230"]);
    assert_eq!(code("@shot h = basic c\nA !h,16 c"), ["W0111", "E0230"]);
    assert_eq!(code("@shot h = basic c\nA !h, c"), ["W0111", "E0202"]);
    assert_eq!(
        code("@shot h = basic c\n@shot g = basic !h c\nA !g c"),
        ["W0111", "E0230"]
    );
    assert_eq!(code("A !nope c"), ["E0415"]);
    assert_eq!(
        code("@shot h = basic c\n@shot h = basic d\nA !h c"),
        ["E0416"]
    );
    assert_eq!(code("@shot h = basic c1 c1 c1 c1 c1 c1\nA !h c"), ["E0417"]);
    assert_eq!(code("@shot h = nosynth c\nA !h c"), ["E0501"]);
    assert_eq!(code("@shot h = basic c\nA c"), ["W0111"]);
    // 中身の誤りは中身の位置で返す
    let (_, d) = compile_with_diagnostics("@shot h = basic o12 c\nA !h c");
    assert_eq!(d[0].code, "E0301");
    assert_eq!((d[0].span.line, d[0].span.col), (1, 17));
    // 中身の音源のトラック数・パラメータで検査する
    let (_, d) = compile_with_diagnostics("@shot h = ay %noise=99 c\nA !h c");
    assert_eq!(d[0].code, "E0301");
}

#[test]
fn shots_are_not_in_the_binary() {
    let song = compile("@shot h = basic c\nA !h c").unwrap();
    assert_eq!(binary::encode(&song), Err(binary::EncodeError::Shot));
}

#[test]
fn rendering_is_deterministic() {
    let song = compile("@shot h = basic @4 o4 c8\nA [c8 !h c8]4").unwrap();
    assert_eq!(render_to_vec(&song, 44_100), render_to_vec(&song, 44_100));
}

#[test]
fn info_lists_the_shots() {
    let song = compile("@shot h duck = basic @1 c8\nA [!h c]3").unwrap();
    let info = pikopiko::describe(&song);
    assert_eq!(info.shots.len(), 1);
    assert_eq!(info.shots[0].name, "h");
    assert_eq!(info.shots[0].synth, "basic");
    assert!(info.shots[0].duck);
    assert_eq!(info.shots[0].count, 3);
    assert!((info.shots[0].secs - 0.25).abs() < 1e-9);
}
