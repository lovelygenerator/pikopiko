//! JS 向けの口の中身（`pikopiko_wasm::core`）の動き。wasm-bindgen を通さず、ホストで確かめる。

use std::sync::Arc;

use pikopiko_wasm::core::{self, CorePlayer, Options};

fn opts(json: &str) -> Options {
    core::parse_options(json).unwrap()
}

#[test]
fn options_accept_empty_and_known_fields_only() {
    assert!(core::parse_options("").is_ok());
    assert!(core::parse_options(r#"{"lang":"ja","dialect":"pikopiko"}"#).is_ok());
    assert!(core::parse_options(r#"{"nope":1}"#).is_err());
    assert!(core::parse_options("{").is_err());
}

#[test]
fn compile_returns_song_and_report_json() {
    let c = core::compile("A t120 o4 l4 c d e f", &opts("")).unwrap();
    assert!(c.song.is_some());
    let v: serde_json::Value = serde_json::from_str(&c.diagnostics_json).unwrap();
    assert_eq!(v["errors"], 0);
    assert_eq!(v["ok"], true);
}

#[test]
fn diagnostics_follow_the_language_option() {
    let en = core::compile("A c d e q", &opts(r#"{"lang":"en"}"#)).unwrap();
    let ja = core::compile("A c d e q", &opts(r#"{"lang":"ja"}"#)).unwrap();
    assert!(en.song.is_none() && ja.song.is_none());
    let msg = |c: &core::Compiled| {
        let v: serde_json::Value = serde_json::from_str(&c.diagnostics_json).unwrap();
        v["diagnostics"][0]["message"].as_str().unwrap().to_string()
    };
    assert!(msg(&en).is_ascii(), "{}", msg(&en));
    assert!(!msg(&ja).is_ascii(), "{}", msg(&ja));
}

#[test]
fn unknown_dialect_is_an_error_not_a_diagnostic() {
    assert!(core::compile("A c", &opts(r#"{"dialect":"nope"}"#)).is_err());
}

#[test]
fn includes_are_passed_as_a_map() {
    let src = "#include \"lead.mml\"\nA $lead c";
    assert!(core::compile(src, &opts("")).unwrap().song.is_none());
    let with = core::compile(src, &opts(r#"{"includes":{"lead.mml":"$lead = @0\n"}}"#)).unwrap();
    assert!(with.song.is_some(), "{}", with.diagnostics_json);
}

fn player(src: &str) -> CorePlayer {
    let song = core::compile(src, &opts("")).unwrap().song.unwrap();
    CorePlayer::new(Arc::new(song), 44_100)
}

#[test]
fn render_fills_both_channels_and_matches_the_player() {
    let src = "A t120 o4 l4 c d e f";
    let mut p = player(src);
    let (mut l, mut r) = (vec![0.0f32; 512], vec![0.0f32; 512]);
    p.render(&mut l, &mut r);
    assert!(l.iter().any(|&x| x != 0.0), "left is not silent");
    // 同じ曲を直接鳴らした音と一致する
    let song = Arc::new(core::compile(src, &opts("")).unwrap().song.unwrap());
    let mut direct = pikopiko::synth::player(song, 44_100);
    let mut buf = vec![[0.0f32; 2]; 512];
    direct.render(&mut buf);
    for i in 0..512 {
        assert_eq!((l[i], r[i]), (buf[i][0], buf[i][1]), "frame {i}");
    }
}

#[test]
fn render_handles_blocks_larger_than_the_worklet_quantum_and_unequal_buffers() {
    let mut p = player("A t120 o4 l4 c d e f");
    let (mut l, mut r) = (vec![9.0f32; 1000], vec![9.0f32; 600]);
    p.render(&mut l, &mut r);
    assert!(l[..600].iter().any(|&x| x != 9.0));
    assert!(
        l[600..].iter().all(|&x| x == 9.0),
        "beyond the shorter buffer is untouched"
    );
}

#[test]
fn commands_cover_the_table_and_reject_unknown_names() {
    let mut p = player("A t120 o4 l4 c d e f g a b > c");
    for (name, a, b) in [
        ("play", 0.0, 0.0),
        ("pause", 0.0, 0.0),
        ("volume", 0.5, 0.0),
        ("tempo", 2.0, 0.0),
        ("loop", 1.0, 0.0),
        ("loop_limit", 2.0, 0.0),
        ("loop_limit", -1.0, 0.0),
        ("seek", 100.0, 0.0),
        ("mute", 0.0, 1.0),
        ("solo", 0.0, 0.0),
        ("solo", -1.0, 0.0),
        ("range", 0.0, -1.0),
        ("transpose", 3.0, 0.0),
        ("cancel_jump", 0.0, 0.0),
        ("stop", 0.0, 0.0),
    ] {
        assert!(p.command(name, a, b), "{name}");
    }
    assert!(!p.command("nope", 0.0, 0.0));
    assert!(!p.command("tempo", 1000.0, 0.0), "out of range");
    assert!(!p.command("volume", -1.0, 0.0));
    assert!(!p.command("jump", 0.0, 9.0), "unknown timing");
}

#[test]
fn seek_moves_the_position() {
    let mut p = player("A t120 o4 l4 c d e f g a b > c");
    assert!(p.command("seek", 1000.0, 0.0));
    let (mut l, mut r) = (vec![0.0f32; 128], vec![0.0f32; 128]);
    p.render(&mut l, &mut r);
    assert!(p.position() >= 1000);
}

#[test]
fn notices_are_selected_and_returned_as_json() {
    let mut p = player("A t240 o4 l16 c d");
    assert!(!p.notify("bogus"));
    assert!(p.notify("finished, bar"));
    let (mut l, mut r) = (vec![0.0f32; 4096], vec![0.0f32; 4096]);
    let mut kinds = Vec::new();
    for _ in 0..40 {
        p.render(&mut l, &mut r);
        while let Some(n) = p.poll_notice() {
            let v: serde_json::Value = serde_json::from_str(&n).unwrap();
            kinds.push(v["type"].as_str().unwrap().to_string());
        }
    }
    assert!(kinds.contains(&"finished".to_string()), "{kinds:?}");
    assert!(p.is_finished());
}

#[test]
fn info_and_binary_come_from_the_song() {
    let song = core::compile("A t120 o4 l4 c d e f", &opts(""))
        .unwrap()
        .song
        .unwrap();
    let info: serde_json::Value = serde_json::from_str(&core::info_json(&song)).unwrap();
    assert!(info.get("tracks").is_some());
    let bin = core::encode_binary(&song, "en").unwrap();
    assert!(!bin.is_empty());
}

// ---- バイナリだけを鳴らす再生役（CoreSequencer） ----

use pikopiko_wasm::core::CoreSequencer;

fn binary(src: &str) -> Vec<u8> {
    let song = core::compile(src, &opts("")).unwrap().song.unwrap();
    core::encode_binary(&song, "en").unwrap()
}

fn sequencer(src: &str) -> CoreSequencer {
    CoreSequencer::new(binary(src), 44_100, "", "en").unwrap()
}

fn block(s: &mut CoreSequencer, n: usize) -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    s.render(&mut l, &mut r);
    (l, r)
}

/// バイナリを鳴らした音は、翻訳した曲を `CorePlayer` で鳴らした音と一致する（128 フレームずつ呼んでも）。
#[test]
fn sequencer_matches_the_player() {
    let src = "A t120 o4 l8 c d e f g a b > c\nB o3 l4 c g";
    let mut seq = sequencer(src);
    let mut p = player(src);
    for _ in 0..40 {
        let (sl, sr) = block(&mut seq, 128);
        let (mut pl, mut pr) = (vec![0.0f32; 128], vec![0.0f32; 128]);
        p.render(&mut pl, &mut pr);
        assert_eq!((sl, sr), (pl, pr));
    }
    assert_eq!(seq.position(), p.position());
}

/// 音源は名前で選ぶ。空ならヘッダーの番号、知らない名前・壊れたバイナリは誤り（文は言語に従う）。
#[test]
fn sequencer_picks_the_synth_and_reports_errors() {
    let bytes = binary("#synth ay-3-8912\nA t120 o4 l4 c d e f");
    let ay = CoreSequencer::new(bytes.clone(), 44_100, "", "en");
    assert!(ay.is_ok());
    let mut by_name = CoreSequencer::new(bytes.clone(), 44_100, "ay-3-8912", "en").unwrap();
    let mut by_header = ay.unwrap();
    assert_eq!(block(&mut by_name, 512), block(&mut by_header, 512));
    let other = CoreSequencer::new(bytes, 44_100, "basic", "en");
    assert!(other.is_ok());
    assert!(CoreSequencer::new(binary("A c"), 44_100, "nope", "en").is_err());
    let en = CoreSequencer::new(vec![1, 2, 3], 44_100, "", "en")
        .err()
        .unwrap();
    let ja = CoreSequencer::new(vec![1, 2, 3], 44_100, "", "ja")
        .err()
        .unwrap();
    assert!(en.is_ascii(), "{en}");
    assert!(!ja.is_ascii(), "{ja}");
}

#[test]
fn sequencer_commands_follow_the_player_table() {
    let mut s = sequencer("A t120 o4 l4 [c d e f]4\nB o3 l4 [c g]8");
    assert!(!s.command("nope", 0.0, 0.0));
    assert!(!s.command("jump", 0.0, 9.0));
    assert!(!s.command("tempo", 0.0, 0.0));
    // 一時停止は無音で、位置が進まない。再開で鳴る
    assert!(s.command("pause", 0.0, 0.0));
    let (l, _) = block(&mut s, 2048);
    assert!(l.iter().all(|&x| x == 0.0));
    assert_eq!(s.position(), 0);
    assert!(s.command("play", 0.0, 0.0));
    let (l, _) = block(&mut s, 2048);
    assert!(l.iter().any(|&x| x != 0.0));
    // 全トラックをミュートすると無音、ソロで戻る、ソロ解除で全部
    assert!(s.command("mute", 0.0, 1.0));
    assert!(s.command("mute", 1.0, 1.0));
    let (l, _) = block(&mut s, 2048);
    assert!(l.iter().all(|&x| x == 0.0));
    assert!(s.command("solo", 1.0, 0.0));
    let (l, _) = block(&mut s, 2048);
    assert!(l.iter().any(|&x| x != 0.0));
    assert!(s.command("solo", -1.0, 0.0));
    assert!(s.command("mute", 0.0, 0.0));
    // テンポ倍率で位置の進みが変わる
    let before = s.position();
    block(&mut s, 4410);
    let one = s.position() - before;
    assert!(s.command("tempo", 2.0, 0.0));
    let before = s.position();
    block(&mut s, 4410);
    let two = s.position() - before;
    assert!(two > one * 3 / 2, "{one} {two}");
    // シークと停止
    assert!(s.command("seek", 0.0, 0.0));
    block(&mut s, 128);
    assert!(s.position() < 20_000);
    assert!(s.command("stop", 0.0, 0.0));
    assert_eq!(s.position(), 0);
}

#[test]
fn sequencer_notices_are_json_like_the_player() {
    let mut s = sequencer("A t240 o4 l16 c d");
    assert!(!s.notify("bogus"));
    assert!(s.notify("finished, bar"));
    let mut kinds = Vec::new();
    for _ in 0..40 {
        block(&mut s, 4096);
        while let Some(n) = s.poll_notice() {
            let v: serde_json::Value = serde_json::from_str(&n).unwrap();
            kinds.push(v["type"].as_str().unwrap().to_string());
        }
    }
    assert!(kinds.contains(&"finished".to_string()), "{kinds:?}");
    assert!(s.is_finished());
    // 終わったあとの `play` は頭から鳴らし直す
    assert!(s.command("play", 0.0, 0.0));
    assert!(!s.is_finished());
}

#[test]
fn notes_and_note_edits_go_through_json() {
    let src = "A o4 l8 c d4 r2 [e f]2";
    let list: serde_json::Value =
        serde_json::from_str(&core::notes_json(src, &opts("")).unwrap()).unwrap();
    assert_eq!(list[1]["key"], 62);
    assert_eq!(list[1]["editable"], true);
    assert_eq!(list[2]["editable"], false);
    let span = list[1]["span"].to_string();
    let op = format!(r#"{{"op":"length","span":{span},"ticks":20160}}"#);
    assert_eq!(
        core::edit_note(src, &op, &opts("")).unwrap(),
        "A o4 l8 c d2 r4 [e f]2"
    );
    let op = r#"{"op":"insert","track":"A","tick":15120,"key":72,"ticks":5040}"#;
    assert_eq!(
        core::edit_note(src, op, &opts("")).unwrap(),
        "A o4 l8 c d4 >c8< r4. [e f]2"
    );
    let span = list[1]["span"].to_string();
    let op = format!(r#"{{"op":"pitch","span":{span},"key":65}}"#);
    assert_eq!(
        core::edit_note(src, &op, &opts("")).unwrap(),
        "A o4 l8 c f4 r2 [e f]2"
    );
    // 断った理由は言語の文
    let span = list[2]["span"].to_string();
    let op = format!(r#"{{"op":"delete","span":{span}}}"#);
    let en = core::edit_note(src, &op, &opts("")).unwrap_err();
    let ja = core::edit_note(src, &op, &opts(r#"{"lang":"ja"}"#)).unwrap_err();
    assert!(en.is_ascii() && !ja.is_ascii(), "{en} / {ja}");
    assert!(core::edit_note(src, r#"{"op":"nope"}"#, &opts("")).is_err());
}

#[test]
fn tokens_timbres_and_timbre_params_go_through_json() {
    let toks: serde_json::Value = serde_json::from_str(&core::tokens_json("A c4")).unwrap();
    assert!(toks.as_array().unwrap().len() >= 2);
    assert!(toks[0]["bytes"]["start"].is_u64());
    let src = "#synth sfx\n$jump = @5 %freq=62\nA $jump o4 c4";
    let list: serde_json::Value =
        serde_json::from_str(&core::timbres_json(src, &opts("")).unwrap()).unwrap();
    assert_eq!(list[0]["target"]["macro"], "jump");
    assert_eq!(list[0]["tone"], 5);
    let out =
        core::set_timbre_params(src, r#"{"macro":"jump"}"#, r#"{"freq":70}"#, &opts("")).unwrap();
    assert_eq!(out, "#synth sfx\n$jump = @5 %freq=70\nA $jump o4 c4");
    assert!(core::set_timbre_params(src, r#"{"track":"Z"}"#, "{}", &opts("")).is_err());
}
