//! マーカー（`@mark`）・拍子（`#meter`）・移動（`JumpToMarker`）・通知。

use std::sync::Arc;

use pikopiko::{
    compile, describe, Command, JumpAt, Meter, Notice, NoticeMask, Player, NOTATION_SCALE,
};

const S: u64 = NOTATION_SCALE as u64;
const SR: u32 = 8_000;

fn codes(src: &str) -> Vec<&'static str> {
    match compile(src) {
        Ok(_) => Vec::new(),
        Err(d) => d.iter().map(|d| d.code).collect(),
    }
}

/// 警告も含めた診断のコード（`@bar` の W0113 は警告なので `compile` では見えない）。
fn all_codes(src: &str) -> Vec<&'static str> {
    pikopiko::compile_with_diagnostics(src)
        .1
        .iter()
        .map(|d| d.code)
        .collect()
}

fn notices(p: &mut Player) -> Vec<Notice> {
    std::iter::from_fn(|| p.poll_notice()).collect()
}

fn render(p: &mut Player, frames: usize) {
    let mut buf = vec![[0.0f32; 2]; frames];
    for chunk in buf.chunks_mut(100) {
        p.render(chunk);
    }
}

#[test]
fn markers_and_meter_are_read() {
    let song =
        compile("#meter 3/4\nA t120 c4 @mark verse d4 e4 @mark chorus f2.\nB r2 @mark bass c4")
            .unwrap();
    let names: Vec<(&str, u64)> = song
        .markers
        .iter()
        .map(|m| (m.name.as_str(), m.tick))
        .collect();
    // tick の順（トラックをまたいで）
    assert_eq!(
        names,
        [("verse", 480 * S), ("bass", 960 * S), ("chorus", 1440 * S)]
    );
    assert_eq!(song.meter, Meter { num: 3, den: 4 });
    assert_eq!(song.marker_index("chorus"), Some(2));
    assert_eq!(song.marker_index("none"), None);
    let info = describe(&song);
    assert_eq!(info.markers.len(), 3);
    assert_eq!(info.markers[0].secs, 0.5);
    // 音には影響しない
    let plain = compile("#meter 3/4\nA t120 c4 d4 e4 f2.\nB r2 c4").unwrap();
    let ev = |s: &pikopiko::Song| -> Vec<_> { s.events.iter().map(|e| (e.tick, e.kind)).collect() };
    assert_eq!(ev(&song), ev(&plain));
    assert_eq!(compile("A c").unwrap().meter, Meter::default());
}

#[test]
fn marker_errors() {
    assert_eq!(codes("A c @mark"), ["E0229"]);
    assert_eq!(codes("A c @mark 1st"), ["E0229"]);
    assert_eq!(codes("A @mark a c @mark a d"), ["E0413"]);
    // 別のトラックの同じ名前：同じ位置なら区間の頭がそろっている印（マーカーは 1 つ）、違えば E0418
    assert!(codes("A @mark a c\nB @mark a d").is_empty());
    assert_eq!(codes("A c @mark a d\nB @mark a d"), ["E0418"]);
    assert_eq!(codes("A [c @mark a d]2"), ["E0414"]);
    assert_eq!(codes("$m = c @mark a\nA $m"), ["E0414"]);
    assert_eq!(codes("#meter 3/5\nA c"), ["E0228"]);
    assert_eq!(codes("#meter 0/4\nA c"), ["E0228"]);
    assert_eq!(codes("#meter 4\nA c"), ["E0228"]);
    assert_eq!(codes("#meter 3/4\n#meter 4/4\nA c"), ["E0218"]);
}

#[cfg(feature = "serde")]
#[test]
fn json_keys_only_when_used() {
    let plain = serde_json::to_value(describe(&compile("A c").unwrap())).unwrap();
    assert!(plain.get("markers").is_none() && plain.get("meter").is_none());
    let v = serde_json::to_value(describe(&compile("#meter 6/8\nA c @mark x d").unwrap())).unwrap();
    assert_eq!(v["meter"], serde_json::json!({ "num": 6, "den": 8 }));
    assert_eq!(v["markers"][0]["name"], "x");
}

#[test]
fn marker_bar_and_beat_notices() {
    // 120 BPM の 4分音符 = 0.5 秒。3/4 拍子
    let song = Arc::new(compile("#meter 3/4\nA t120 l4 c d e @mark two f g a").unwrap());
    let mut p = Player::new(song, SR);
    p.handle(Command::SetNotify(NoticeMask::ALL));
    render(&mut p, SR as usize * 2); // 4 拍
    let n = notices(&mut p);
    assert_eq!(
        n,
        [
            Notice::Bar(0),
            Notice::Beat { bar: 0, beat: 0 },
            Notice::Beat { bar: 0, beat: 1 },
            Notice::Beat { bar: 0, beat: 2 },
            Notice::Marker { index: 0 },
            Notice::Bar(1),
            Notice::Beat { bar: 1, beat: 0 },
        ]
    );
    // 既定では拍と小節は出さない
    let mut p = Player::new(Arc::new(compile("A t120 l4 c @mark m d").unwrap()), SR);
    render(&mut p, SR as usize * 2);
    assert_eq!(
        notices(&mut p),
        [Notice::Marker { index: 0 }, Notice::Finished]
    );
}

#[test]
fn jump_now_and_at_the_next_bar() {
    let src = "A t120 l4 @mark intro c d e f @mark loop g a b >c<";
    let song = Arc::new(compile(src).unwrap());
    let lp = song.marker_index("loop").unwrap();
    let intro = song.marker_index("intro").unwrap();

    let mut p = Player::new(song.clone(), SR);
    p.handle(Command::JumpToMarker {
        marker: lp,
        at: JumpAt::Now,
    });
    assert_eq!(p.position(), 4 * 480 * S);
    assert_eq!(notices(&mut p), [Notice::Jumped { marker: lp }]);

    // 小節の途中（1.5 拍目）で頼むと、次の小節の頭（4 拍目）で移る
    let mut p = Player::new(song.clone(), SR);
    render(&mut p, SR as usize * 3 / 4);
    p.handle(Command::JumpToMarker {
        marker: lp,
        at: JumpAt::Bar,
    });
    render(&mut p, SR as usize / 2);
    assert!(p.position() < 4 * 480 * S, "まだ移っていない");
    render(&mut p, SR as usize * 3 / 2);
    // 2 秒（次の小節の頭）で loop（4 拍目）へ移り、2.75 秒の時点では 4 + 1.5 拍目
    let pos = p.position();
    assert!(
        (5 * 480 * S + 239 * S..=5 * 480 * S + 241 * S).contains(&pos),
        "{}",
        pos / S
    );
    assert!(notices(&mut p).contains(&Notice::Jumped { marker: lp }));

    // 拍の頭で
    let mut p = Player::new(song.clone(), SR);
    render(&mut p, SR as usize / 4);
    p.handle(Command::JumpToMarker {
        marker: lp,
        at: JumpAt::Beat,
    });
    render(&mut p, SR as usize / 4 + 10);
    let pos = p.position();
    assert!((4 * 480 * S..4 * 480 * S + 40 * S).contains(&pos), "{pos}");

    // 曲の終わりで（ループの代わりに）、取り消し
    let mut p = Player::new(song.clone(), SR);
    p.handle(Command::SetLooping(true));
    p.handle(Command::JumpToMarker {
        marker: intro,
        at: JumpAt::End,
    });
    render(&mut p, SR as usize * 4 + 100);
    assert_eq!(p.loops_done(), 0);
    assert!(notices(&mut p).contains(&Notice::Jumped { marker: intro }));
    p.handle(Command::JumpToMarker {
        marker: lp,
        at: JumpAt::Bar,
    });
    p.handle(Command::CancelJump);
    render(&mut p, SR as usize * 3);
    assert!(!notices(&mut p).contains(&Notice::Jumped { marker: lp }));

    // 知らない番号は何もしない。再生範囲の外へは出ない
    let mut p = Player::new(song, SR);
    p.handle(Command::JumpToMarker {
        marker: 9,
        at: JumpAt::Now,
    });
    assert_eq!(p.position(), 0);
    p.handle(Command::SetRange {
        start: 0,
        end: Some(2 * 480 * S),
    });
    p.handle(Command::JumpToMarker {
        marker: lp,
        at: JumpAt::Now,
    });
    assert_eq!(p.position(), 2 * 480 * S);
}

#[test]
fn loop_notices() {
    let mut p = Player::new(Arc::new(compile("A t240 c8").unwrap()), SR);
    p.handle(Command::SetLooping(true));
    p.handle(Command::SetLoopLimit(Some(2)));
    render(&mut p, SR as usize);
    assert_eq!(
        notices(&mut p),
        [Notice::Looped(1), Notice::Looped(2), Notice::Finished]
    );
}

/// 同じ名前のマーカーを複数のトラックに置いても、マーカーは 1 つ（位置はそのトラックたちで同じ）。
#[test]
fn same_marker_in_several_tracks_is_one_marker() {
    let song = compile("A l4 c d e f @mark verse g\nB l1 c @mark verse d").unwrap();
    assert_eq!(song.markers.len(), 1);
    assert_eq!(song.markers[0].tick, pikopiko::WHOLE_TICKS as u64);
}

/// `@bar`：小節の頭なら何も出さず、ずれていれば W0113。音には影響しない。
#[test]
fn bar_checks() {
    // 合っている（番号つき・番号なし、ループとマクロの中、拍子）
    assert!(all_codes("A l4 c d e f @bar 2 g a b > c < @bar 3 [c d e f @bar]2 @bar 5").is_empty());
    assert!(all_codes("$p = l4 c d e f @bar\nA $p $p @bar 3").is_empty());
    assert!(all_codes("#meter 3/4\nA l4 c d e @bar 2 f g a @bar").is_empty());
    // ずれている：前（短い）・後ろ（長い）・番号なし
    assert_eq!(all_codes("A l4 c d e @bar 2 f"), ["W0113"]);
    assert_eq!(all_codes("A l4 c d e f g @bar 2"), ["W0113"]);
    assert_eq!(all_codes("A l4 c d e @bar"), ["W0113"]);
    // ループで何度もずれても、同じ `@bar` は 1 回だけ
    assert_eq!(all_codes("A l4 [c d e @bar]4"), ["W0113"]);
    // 拍子で小節の長さが変わる
    assert_eq!(all_codes("#meter 3/4\nA l4 c d e f @bar 2"), ["W0113"]);
    // 番号が正しくない
    assert_eq!(all_codes("A c @bar 0 d"), ["E0231"]);
    // 音には影響しない
    let ev = |s: &pikopiko::Song| -> Vec<_> { s.events.iter().map(|e| (e.tick, e.kind)).collect() };
    assert_eq!(
        ev(&compile("A l4 c d e f @bar 2 g @bar").unwrap()),
        ev(&compile("A l4 c d e f g").unwrap())
    );
}

/// W0113 の文：今の位置と、手前が何の長さだけ短い・長いかを休符の書き方で示す。
#[test]
fn bar_check_message_shows_position_and_rest() {
    let diags = pikopiko::compile_with_diagnostics("A l4 c d e @bar 2 f").1;
    let d = diags.iter().find(|d| d.code == "W0113").unwrap();
    let m = d.message_in("ja");
    assert!(m.contains("1 小節目 4 拍目") && m.contains("`r4`"), "{m}");
    let diags = pikopiko::compile_with_diagnostics("A l4 [c8 d e f @bar]2").1;
    let m = diags[0].message_in("ja");
    assert!(m.contains("`r8`") && m.contains("`r2^4^8`"), "{m}");
}

/// 1 か所ずれた後、前のずれを引きずっているだけの確認は出さない（最初の 1 つを直せば消える）。
#[test]
fn bar_checks_do_not_cascade() {
    let sorted = |src: &str| {
        let mut c = all_codes(src);
        c.sort();
        c
    };
    // 区間の頭がずれたトラック：その後の区間の @bar と @mark はまとめて 1 つずつ
    assert_eq!(
        sorted("A l1 c @bar 2 @mark x c @bar 3 @mark y c @bar 4 @mark z c\nB l2 c @bar 2 @mark x c1 @bar 3 @mark y c1 @bar 4 @mark z c1"),
        ["E0418", "W0113"]
    );
    // フレーズが短いと使うたびにずれが積み重なるが、そのトラックでは最初の 1 つだけ
    assert_eq!(
        all_codes("$p = l4 c d e @bar\nA $p $p $p @bar 4 $p"),
        ["W0113"]
    );
    // 番号つきの @bar が合えば覚えを消すので、後で別にずれたらまた知らせる
    assert_eq!(
        all_codes("A l4 c d e @bar 2 r4 c d e f @bar 3 c d e @bar 4"),
        ["W0113", "W0113"]
    );
}

/// マクロの中の `@bar` は位置がマクロの定義を指すので、文にトラックの名前を入れ、使ったトラックごとに知らせる。
#[test]
fn bar_check_in_macro_names_each_track() {
    let (_, diags) =
        pikopiko::compile_with_diagnostics("$p = l4 c d e @bar\nA $p $p\nB l1 c c\nC l1 c $p");
    let msgs: Vec<String> = diags
        .iter()
        .filter(|d| d.code == "W0113")
        .map(|d| d.message_in("ja"))
        .collect();
    assert_eq!(msgs.len(), 2, "{msgs:?}");
    assert!(
        msgs[0].starts_with("トラック A の") && msgs[0].contains("1 小節目 4 拍目"),
        "{msgs:?}"
    );
    assert!(
        msgs[1].starts_with("トラック C の") && msgs[1].contains("2 小節目 4 拍目"),
        "{msgs:?}"
    );
    // 同じトラックでループの中を何度も通っても 1 回
    assert_eq!(all_codes("$p = l4 c d e @bar\nA [$p]4"), ["W0113"]);
}
