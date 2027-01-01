//! MCP サーバーの単体テスト（ツールの処理を同期の関数として直接呼ぶ）。
//!
//! 話題ごとの部品に分ける：書き出し（`render`）・ステム（`stems`）・音色の書き換え（`timbre`）・録音のフォルダー
//! （`samples`）。ここには、部品が共有する補助（サーバーと引数の作り方）と、そのほかのツールのテストを置く。

use super::*;
use crate::inline::hex;

mod render;
#[cfg(feature = "pcm")]
mod samples;
mod stems;
#[cfg(feature = "va")]
mod timbre;

fn server() -> PikoServer {
    let dir = std::env::temp_dir().join(format!("pikopiko-mcp-test-{}", std::process::id()));
    PikoServer::new(Config {
        out_dir: dir,
        lang: "ja",
        ..Config::default()
    })
}

/// 長さの上限を変えたサーバー。
fn server_with_limit(max: f64) -> PikoServer {
    PikoServer::new(Config {
        max_render_secs: max,
        ..server().config().clone()
    })
}

fn structured(r: &CallToolResult) -> &Value {
    r.structured_content.as_ref().expect("structured_content")
}

fn check_args(src: &str) -> CheckArgs {
    CheckArgs {
        mml: src.into(),
        dialect: None,
        includes: None,
        peak: None,
    }
}

fn mml(src: &str) -> MmlArgs {
    MmlArgs {
        mml: src.into(),
        dialect: None,
        includes: None,
    }
}

#[test]
fn base64_matches_known_values() {
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foo"), "Zm9v");
    assert_eq!(base64(b"foobar"), "Zm9vYmFy");
}

#[test]
fn check_reports_diagnostics_without_failing() {
    let r = server().do_check(&check_args("A c# v99"));
    assert_eq!(r.is_error, Some(false));
    let v = structured(&r);
    assert_eq!(v["ok"], false);
    assert_eq!(v["errors"], 2);
    let d = &v["diagnostics"][0];
    assert_eq!(d["code"], "E0104");
    assert_eq!(d["suggestion"], "+");
    assert_eq!(d["span"]["line"], 1);
    assert_eq!(d["severity"], "error");
}

#[test]
fn check_ok_has_warnings_only() {
    let r = server().do_check(&check_args("$unused = c\nA d"));
    let v = structured(&r);
    assert_eq!(v["ok"], true);
    assert_eq!(v["warnings"], 1);
    assert_eq!(v["diagnostics"][0]["code"], "W0101");
}

#[test]
fn dialect_and_size_are_validated() {
    let r = server().do_check(&CheckArgs {
        mml: "A C D".into(),
        dialect: Some("classic".into()),
        includes: None,
        peak: None,
    });
    assert_eq!(structured(&r)["ok"], true);
    let r = server().do_check(&CheckArgs {
        mml: "A c".into(),
        dialect: Some("clasic".into()),
        includes: None,
        peak: None,
    });
    assert_eq!(r.is_error, Some(true));
    assert!(structured(&r)["error"]
        .as_str()
        .unwrap()
        .contains("classic-reversed"));
    let r = server().do_check(&check_args(&"A c\n".repeat(MAX_SOURCE_BYTES)));
    assert_eq!(r.is_error, Some(true));
}

#[test]
fn describe_returns_numbers_or_fails_with_diagnostics() {
    let r = server().do_describe(&mml("@env p = 15 9\nA t60 @env p o4 c e g\nB @3 o2 c2."));
    assert_eq!(r.is_error, Some(false));
    let v = structured(&r);
    assert_eq!(v["ok"], true);
    let info = &v["info"];
    assert_eq!(info["tracks"][0]["note_count"], 3);
    assert_eq!(info["tracks"][0]["lowest_note"], "o4c");
    assert_eq!(info["tracks"][0]["envelopes"][0], "p");
    assert_eq!(info["tracks"][1]["tones"][0], 3);
    assert_eq!(info["duration_secs"], 3.0);
    assert_eq!(info["key"]["name"], "C major");
    assert_eq!(info["key"]["mode"], "major");

    let r = server().do_describe(&mml("A C"));
    assert_eq!(r.is_error, Some(true));
    let v = structured(&r);
    assert_eq!(v["ok"], false);
    assert_eq!(v["diagnostics"][0]["code"], "E0102");
    assert!(v["error"].as_str().unwrap().contains("check_mml"));
    assert!(v.get("info").is_none());
}

#[test]
fn build_returns_sizes_and_optional_hex() {
    let src = "#synth ay\nA t140 l8 o4 [cegc >c<gec]2 [fafc >c<afa]2";
    let r = server().do_build(&BuildArgs {
        mml: src.into(),
        dialect: None,
        includes: None,
        include_hex: Some(true),
        inline: None,
    });
    let v = structured(&r);
    let b = &v["binary"];
    assert_eq!(b["format"], 1);
    let total = b["sizes"]["total"].as_u64().unwrap() as usize;
    assert_eq!(b["hex"].as_str().unwrap().len(), total * 2);
    assert!(b["sizes"]["uncompressed"].as_u64().unwrap() > total as u64);
    // 16進数は実際の encode と同じ
    let song = pikopiko::compile(src).unwrap();
    assert_eq!(
        b["hex"].as_str().unwrap(),
        hex(&pikopiko::export::binary::encode(&song).unwrap())
    );
    // 形式の版はいつも 1
    let r = server().do_build(&BuildArgs {
        mml: "@env p = 15 9\nA @env p c".into(),
        dialect: None,
        includes: None,
        include_hex: None,
        inline: None,
    });
    assert_eq!(structured(&r)["binary"]["format"], 1);
    assert!(structured(&r)["binary"].get("hex").is_none());
    // 大きすぎる 16 進数は省く
    // 後方参照で縮まない、疑似乱数の長い曲
    let mut x: u32 = 12345;
    let mut long = String::from("A l32 ");
    for _ in 0..80_000 {
        x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        long.push(['c', 'd', 'e', 'f', 'g', 'a', 'b'][(x >> 24) as usize % 7]);
        long.push_str(["32", "16", "8"][(x >> 16) as usize % 3]);
    }
    let r = server().do_build(&BuildArgs {
        mml: long,
        dialect: None,
        includes: None,
        include_hex: Some(true),
        inline: None,
    });
    assert_eq!(r.is_error, Some(false), "{r:?}");
    let b = &structured(&r)["binary"];
    assert!(b["sizes"]["total"].as_u64().unwrap() > INLINE_LIMIT as u64);
    assert!(b.get("hex").is_none() && b.get("hex_omitted").is_some());
}

#[test]
fn spec_and_synths_tools() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let s = server();
    let spec = rt.block_on(s.get_spec()).unwrap();
    let ContentBlock::Text(t) = &spec.content[0] else {
        panic!("テキストのはず");
    };
    assert_eq!(t.text, pikopiko::SPEC);
    let synths = rt
        .block_on(s.list_synths(Parameters(ListSynthsArgs::default())))
        .unwrap();
    let v = structured(&synths);
    let names: Vec<&str> = v["synths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    // 機能で入れた拡張音源が、内蔵の4つの後に va・sfx・sfx-hd の順で並ぶ
    let mut expected = vec!["basic", "ay-3-8912", "ym2149", "buzzer"];
    if cfg!(feature = "sn76489") {
        expected.push("sn76489");
    }
    if cfg!(feature = "apu2a03") {
        expected.push("2a03");
    }
    if cfg!(feature = "scc") {
        expected.push("scc");
    }
    if cfg!(feature = "dmg") {
        expected.push("dmg");
    }
    if cfg!(feature = "fm4") {
        expected.push("fm4");
    }
    if cfg!(feature = "pcm") {
        expected.push("pcm");
    }
    if cfg!(feature = "va") {
        expected.push("va");
    }
    if cfg!(feature = "sfx") {
        expected.push("sfx");
    }
    if cfg!(feature = "sfx-hd") {
        expected.push("sfx-hd");
    }
    if cfg!(feature = "voice") {
        expected.push("voice");
    }
    assert_eq!(names, expected);
    assert_eq!(v["synths"][1]["params"][0]["name"], "env");
}

#[test]
fn build_inline_formats_and_limits() {
    let src = "#synth ay\nA t140 l8 o4 cdefgab>c";
    let bin = pikopiko::export::binary::encode(&pikopiko::compile(src).unwrap()).unwrap();
    let go = |inline: Option<&str>, server: &PikoServer| {
        server.do_build(&BuildArgs {
            mml: src.into(),
            dialect: None,
            includes: None,
            include_hex: None,
            inline: inline.map(str::to_string),
        })
    };
    let r = go(Some("base64"), &server());
    let i = &structured(&r)["binary"]["inline"];
    assert_eq!(i["format"], "base64");
    assert_eq!(i["bytes"].as_u64().unwrap() as usize, bin.len());
    assert_eq!(i["text"].as_str().unwrap(), crate::inline::base64(&bin));
    let r = go(Some("rust"), &server());
    let text = structured(&r)["binary"]["inline"]["text"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(text.starts_with(&format!("pub static SONG: [u8; {}]", bin.len())));
    // 知らない書き方は誤り（使える名前つき）
    let r = go(Some("octal"), &server());
    assert_eq!(r.is_error, Some(true));
    // 上限（--max-inline）を超えると返さず、理由を添える
    let small = PikoServer::new(Config {
        max_inline: 4,
        ..Config::default()
    });
    let r = go(Some("hex"), &small);
    let b = &structured(&r)["binary"];
    assert!(b.get("inline").is_none() && b.get("hex").is_none());
    assert!(b["inline_omitted"].is_string() && b["hex_omitted"].is_string());
}
