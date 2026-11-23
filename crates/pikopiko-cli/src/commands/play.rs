//! `play`：音声デバイスで鳴らす（`audio` 機能。なければ使えないことを伝える）。
//!
//! デバイスを開く前に、曲と引数の誤りをすべて確かめる（`prepare_player`）。開いてから失敗すると
//! 音が途中で切れたり、エラーの文が OS やライブラリの文（英語）になったりするため。

use super::*;

/// 再生の前の準備（デバイスを開く前に、誤りをすべて確かめる）。
pub(super) fn prepare_player(
    song: &std::sync::Arc<pikopiko::Song>,
    sample_rate: u32,
    o: &Opts,
) -> Result<pikopiko::Player, String> {
    prepare_player_from(song, sample_rate, o, o.from)
}

/// [`prepare_player`] の、開始位置（`--from`）を別に渡せる形。`--watch` で差し替えるときは、
/// `--from` ではなく引き継いだ位置から始める。
fn prepare_player_from(
    song: &std::sync::Arc<pikopiko::Song>,
    sample_rate: u32,
    o: &Opts,
    from: Option<f64>,
) -> Result<pikopiko::Player, String> {
    use pikopiko::Command;
    let mut p =
        pikopiko::Player::with_synth(song.clone(), sample_rate, create_synth(song, sample_rate));
    if let Some(name) = &o.track {
        let idx = song.tracks.iter().position(|t| t == name).ok_or_else(|| {
            ta(
                "cli-err-no-track",
                &[
                    ("name", name.as_str().into()),
                    ("names", song.tracks.join(", ").into()),
                ],
            )
        })?;
        p.handle(Command::SetSolo(Some(idx as u8)));
    }
    if let Some(secs) = from {
        let start = pikopiko::secs_to_ticks(song, secs);
        if start >= song.length_ticks && song.length_ticks > 0 {
            return Err(ta(
                "cli-err-from-too-late",
                &[
                    ("secs", secs.to_string().into()),
                    (
                        "length",
                        format!("{:.2}", pikopiko::ticks_to_secs(song, song.length_ticks)).into(),
                    ),
                ],
            ));
        }
        p.handle(Command::SetRange { start, end: None });
        p.handle(Command::Play);
    }
    if o.looping || o.loops.is_some() {
        p.handle(Command::SetLooping(true));
        p.handle(Command::SetLoopLimit(o.loops));
    }
    Ok(p)
}

pub(crate) fn play(src: &str, path: &str, o: &Opts) -> Result<ExitCode, String> {
    let (song, diags) = compile(src, o);
    print_diagnostics(src, path, &diags);
    let Some(song) = song else {
        return Ok(ExitCode::from(1));
    };
    let song = std::sync::Arc::new(song);
    // デバイスを開く前に、オプションの誤りを確かめる
    prepare_player(&song, 44_100, o)?;
    if o.watch {
        return watch_device(&song, path, o);
    }
    play_device(&song, o)
}

#[cfg(feature = "audio")]
/// `--watch` のとき、読み込んだファイル（本文・`#include`・`#sample`）を覚えながらコンパイルする。
/// 返す `Vec` は見張るファイル（本文を先頭に）。
fn compile_watched(
    src: &str,
    path: &str,
    o: &Opts,
) -> (
    Option<pikopiko::Song>,
    Vec<Diagnostic>,
    Vec<std::path::PathBuf>,
) {
    let files = pikopiko::player::watch::WatchedFiles::beside(path);
    let opts = CompileOptions {
        dialect: o.dialect,
        synths: pikopiko::synth::all(),
        include: Some(&files),
        ..Default::default()
    };
    let (song, diags) = compile_with(src, &opts);
    let mut paths = vec![std::path::PathBuf::from(path)];
    paths.extend(files.paths());
    (song, diags, paths)
}

#[cfg(feature = "audio")]
pub(super) fn play_device(
    song: &std::sync::Arc<pikopiko::Song>,
    o: &Opts,
) -> Result<ExitCode, String> {
    let opts = pikopiko::player::mixer::OutputOptions {
        buffer_frames: o.buffer,
        ..Default::default()
    };
    let mut out = pikopiko::player::mixer::Output::open(&opts)
        .map_err(|e| ta("cli-err-audio", &[("error", err_text(&e).into())]))?;
    let p = prepare_player(song, out.sample_rate(), o)?;
    let id = out
        .play_player(p)
        .map_err(|e| ta("cli-err-audio", &[("error", err_text(&e).into())]))?;
    let len = pikopiko::ticks_to_secs(song, song.length_ticks);
    let mode = match (o.looping, o.loops) {
        (_, Some(n)) => ta("cli-play-loops", &[("count", n.into())]),
        (true, None) => t("cli-play-loop-forever"),
        _ => String::new(),
    };
    let buffer = match out.buffer_frames() {
        Some(n) => ta("cli-play-buffer", &[("frames", n.to_string().into())]),
        None => String::new(),
    };
    eprintln!(
        "{}",
        ta(
            "cli-play-status",
            &[
                ("secs", format!("{len:.2}").into()),
                ("rate", out.sample_rate().to_string().into()),
                ("synth", song.synth.name.as_str().into()),
                ("mode", mode.into()),
                ("buffer", buffer.into()),
            ]
        )
    );
    while out.is_playing(id) {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    // 出力バッファに残った音が鳴り終わるのを待つ
    std::thread::sleep(std::time::Duration::from_millis(300));
    Ok(ExitCode::SUCCESS)
}

/// `play --watch`：鳴らしながらファイルを見張り、変わったら読み込み直して差し替える。
///
/// 差し替えは、新しい `Player` を作って、再生位置（tick）を `Seek` で引き継ぎ、ミキサーのフェード
/// （約 30ms）で古いものと入れ替える。診断に誤りがあるときは診断を表示して、古い曲を鳴らし続ける。
/// 曲が最後まで鳴り終わったら終わる（`--loop` なら `Ctrl-C` まで続く）。
#[cfg(feature = "audio")]
fn watch_device(
    song: &std::sync::Arc<pikopiko::Song>,
    path: &str,
    o: &Opts,
) -> Result<ExitCode, String> {
    use pikopiko::player::watch::{resume_tick, Watcher};
    use std::time::Duration;
    const FADE: Duration = Duration::from_millis(30);
    let opts = pikopiko::player::mixer::OutputOptions {
        buffer_frames: o.buffer,
        ..Default::default()
    };
    let mut out = pikopiko::player::mixer::Output::open(&opts)
        .map_err(|e| ta("cli-err-audio", &[("error", err_text(&e).into())]))?;
    let rate = out.sample_rate();
    let mut song = song.clone();
    let p = prepare_player(&song, rate, o)?;
    let mut id = out
        .play_player(p)
        .map_err(|e| ta("cli-err-audio", &[("error", err_text(&e).into())]))?;
    let (_, _, paths) = compile_watched(&read_source(path)?, path, o);
    let mut watcher = Watcher::new(paths, Duration::from_millis(o.watch_interval));
    eprintln!(
        "{}",
        ta(
            "cli-watch-start",
            &[
                (
                    "secs",
                    format!("{:.2}", pikopiko::ticks_to_secs(&song, song.length_ticks)).into()
                ),
                ("count", watcher.paths().count().into()),
            ]
        )
    );
    while out.is_playing(id) {
        std::thread::sleep(Duration::from_millis(50));
        if !watcher.poll() {
            continue;
        }
        // 書き込みの途中で読まないよう、少し待ってから読む
        std::thread::sleep(Duration::from_millis(30));
        let src = match read_source(path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{e}");
                continue;
            }
        };
        let (new_song, diags, paths) = compile_watched(&src, path, o);
        watcher.set_paths(paths);
        print_diagnostics(&src, path, &diags);
        let Some(new_song) = new_song else {
            eprintln!("{}", t("cli-watch-kept"));
            continue;
        };
        let new_song = std::sync::Arc::new(new_song);
        let mut player = match prepare_player_from(&new_song, rate, o, None) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("{e}");
                continue;
            }
        };
        let tick = resume_tick(out.position(id).unwrap_or(0), new_song.length_ticks);
        player.handle(pikopiko::Command::Seek(tick));
        let Ok(new_id) = out.play_player_with_fade_in(player, FADE) else {
            eprintln!("{}", t("cli-watch-kept"));
            continue;
        };
        let _ = out.fade_out_and_stop(id, FADE);
        id = new_id;
        song = new_song;
        eprintln!(
            "{}",
            ta(
                "cli-watch-reloaded",
                &[(
                    "secs",
                    format!("{:.2}", pikopiko::ticks_to_secs(&song, song.length_ticks)).into()
                )]
            )
        );
    }
    std::thread::sleep(Duration::from_millis(300));
    Ok(ExitCode::SUCCESS)
}

#[cfg(not(feature = "audio"))]
fn watch_device(_: &std::sync::Arc<pikopiko::Song>, _: &str, _: &Opts) -> Result<ExitCode, String> {
    Err(t("cli-err-no-audio"))
}

#[cfg(not(feature = "audio"))]
pub(super) fn play_device(
    _: &std::sync::Arc<pikopiko::Song>,
    _: &Opts,
) -> Result<ExitCode, String> {
    Err(t("cli-err-no-audio"))
}
