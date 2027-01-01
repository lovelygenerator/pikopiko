//! 作曲支援のテキスト操作（移調・鍵盤入力の文字列）とプリセット。

use pikopiko::composer::edit::{note_text, transpose, transpose_tracks, Transposed};
use pikopiko::composer::presets::{self, PresetKind, PRESETS};
use pikopiko::{CompileOptions, Dialect, EventKind, Song};

fn opts() -> CompileOptions<'static> {
    CompileOptions::default()
}

/// 全体を選んで移調する。
fn tr_all(src: &str, n: i32) -> Transposed {
    transpose(src, 0..src.chars().count(), n, &opts()).expect("移調できるはず")
}

/// `pat` の最初の出現の文字位置の範囲。
fn sel(src: &str, pat: &str) -> std::ops::Range<usize> {
    let b = src.find(pat).expect("選択する文字列がある");
    let start = src[..b].chars().count();
    start..start + pat.chars().count()
}

/// トラックごとの音の高さ（NoteOn の key）を鳴る順に。
fn keys(song: &Song) -> Vec<(u8, u8)> {
    song.events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::NoteOn { key, .. } => Some((e.track, key)),
            _ => None,
        })
        .collect()
}

fn compile(src: &str) -> Song {
    pikopiko::compile(src).unwrap_or_else(|d| panic!("{src}\n{d:?}"))
}

/// 全体を移調したら、すべての音が n 半音ずれ、ほかは変わらない。
fn assert_shifted(src: &str, n: i32) -> String {
    let t = tr_all(src, n);
    let before = compile(src);
    let after = compile(&t.text);
    let want: Vec<(u8, u8)> = keys(&before)
        .into_iter()
        .map(|(tr, k)| (tr, (k as i32 + n) as u8))
        .collect();
    assert_eq!(keys(&after), want, "{} → {}", src, t.text);
    assert_eq!(before.length_ticks, after.length_ticks);
    t.text
}

#[test]
fn 半音の移調は正規形の音名で書き直す() {
    assert_eq!(tr_all("A c d e f g a b", 1).text, "A c+ d+ f f+ g+ a+ >c<");
    assert_eq!(tr_all("A c+4 d-8. e16", 2).text, "A d+4 d+8. f+16");
}

#[test]
fn 音長と付点と空白は保つ() {
    assert_eq!(tr_all("A l8 c4. d e2^8", 2).text, "A l8 d4. e f+2^8");
}

#[test]
fn tickで書いた音長と連符も保つ() {
    // `%n` と 7 連符はそのまま残る
    assert_eq!(
        tr_all("A c%120 d4^%30 l28 e f", 2).text,
        "A d%120 e4^%30 l28 f+ g"
    );
    assert_shifted("A l%90 c d e r%45 f l28 c d e f g a b", 5);
}

#[test]
fn オクターブをまたぐ音はまとめて囲む() {
    assert_eq!(tr_all("A o4 c d e", 12).text, "A o4 >c d e<");
    assert_eq!(tr_all("A o4 c d e", -12).text, "A o4 <c d e>");
    assert_eq!(tr_all("A o4 a b >c", 3).text, "A o4 >c d< >d+");
    assert_eq!(tr_all("A o4 c r e", 24).text, "A o4 >>c r e<<");
}

#[test]
fn オクターブの指定でまとめを切る() {
    assert_eq!(tr_all("A o4 c o5 c", 12).text, "A o4 >c< o5 >c<");
}

#[test]
fn 全体の移調で音の高さだけがずれる() {
    let src = "#synth basic\n$m = c e g\nA t140 l8 o4 c d e f [g a | b]2 >c< $m\nB o3 l4 c&c e^8 g r {c >c}4 d-";
    for n in [-13, -12, -5, -1, 1, 2, 7, 11, 12, 14] {
        let t = tr_all(src, n);
        // マクロの呼び出しは移調しない（マクロの定義の行は全体に含まれるので移調する）
        assert_eq!(t.skipped_macro_refs.len(), 1);
        let before = compile(src);
        let after = compile(&t.text);
        let shift = |k: u8| (k as i32 + n) as u8;
        assert_eq!(
            keys(&after),
            keys(&before)
                .into_iter()
                .map(|(tr, k)| (tr, shift(k)))
                .collect::<Vec<_>>(),
            "n={n}\n{}",
            t.text
        );
    }
}

#[test]
fn 選んだトラックだけを移調する() {
    let src = "$m = c d\nA o4 l8 c e g $m\nB o2 c4 g4\nA b\nC @1 c c c";
    let t = transpose_tracks(src, &["A", "B"], 1, &opts()).unwrap();
    // A は 2 行とも、B も変わる。C（ドラムなど）とマクロの定義は変わらない
    assert_eq!(
        t.text,
        "$m = c d\nA o4 l8 c+ f g+ $m\nB o2 c+4 g+4\nA >c<\nC @1 c c c"
    );
    assert_eq!(t.notes, 6);
    assert_eq!(t.skipped_macro_refs.len(), 1);
    // 曲にないトラックは何もしない、0 半音ならそのまま
    assert_eq!(transpose_tracks(src, &["Z"], 3, &opts()).unwrap().text, src);
    assert_eq!(transpose_tracks(src, &["A"], 0, &opts()).unwrap().text, src);
    // 音域の外に出るなら診断
    assert!(transpose_tracks("A o9 b", &["A"], 12, &opts()).is_err());
}

#[test]
fn ポルタメントの両端を移調する() {
    let src = "A o4 {c e}4 {b >c}4 d";
    assert_shifted(src, 1);
    assert_shifted(src, 12);
    assert_shifted(src, -1);
    let t = tr_all("A o4 {b >c}4", 1);
    assert_eq!(t.notes, 2);
    assert_eq!(t.text, "A o4 >{c c+}4");
    // ポルタメントの音程差はそのまま
    let song = compile(&t.text);
    let cents: Vec<i16> = song
        .events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Portamento { cents, .. } => Some(cents),
            _ => None,
        })
        .collect();
    assert_eq!(cents, vec![100]);
}

#[test]
fn 範囲の中の音だけを移調する() {
    let src = "A o4 c d e f\nB o4 c d e f";
    let t = transpose(src, sel(src, "d e"), 2, &opts()).unwrap();
    assert_eq!(t.text, "A o4 c e f+ f\nB o4 c d e f");
    assert_eq!(t.notes, 2);
    // 音符の途中で切れた範囲の音は含めない
    let r = sel(src, "c d");
    let t = transpose(src, r.start + 1..r.end, 1, &opts()).unwrap();
    assert_eq!(t.text, "A o4 c d+ e f\nB o4 c d e f");
}

#[test]
fn ループの中も移調し後ろのオクターブは変わらない() {
    let src = "A o4 [c b]2 c";
    let text = assert_shifted(src, 1);
    assert_eq!(text, "A o4 [c+ >c<]2 c+");
    // `|` で抜ける最終周でもオクターブが戻るよう、囲みを `|` で切る
    let text = assert_shifted("A o4 [g a | b]2 c", -13);
    assert_eq!(text, "A o4 [<f+ g+> | <a+>]2 <<b>>");
}

#[test]
fn マクロの定義を選べば中身を移調する() {
    let src = "$m = c d\nA o4 $m e";
    let t = transpose(src, sel(src, "c d"), 2, &opts()).unwrap();
    assert_eq!(t.text, "$m = d e\nA o4 $m e");
    let t = transpose(src, sel(src, "$m e"), 2, &opts()).unwrap();
    assert_eq!(t.text, "$m = c d\nA o4 $m f+");
    assert_eq!(t.skipped_macro_refs.len(), 1);
}

#[test]
fn 音域の外に出るなら誤りを返す() {
    let err = transpose("A o9 b", 0..6, 1, &opts()).unwrap_err();
    assert!(err.iter().all(|d| d.is_error()));
    assert!(!err.is_empty());
    let err = transpose("A o0 c", 0..6, -1, &opts()).unwrap_err();
    assert!(!err.is_empty());
}

#[test]
fn 元に誤りがあれば移調しない() {
    let err = transpose("A c# d", 0..6, 1, &opts()).unwrap_err();
    assert_eq!(err[0].code, "E0104");
}

#[test]
fn 伸ばしとタイは囲みの中に入れる() {
    assert_eq!(tr_all("A o4 c^8 d&d e", 12).text, "A o4 >c^8 d&d e<");
    assert_eq!(tr_all("A o4 b4^8 c", 1).text, "A o4 >c4^8< c+");
    // つないだ音の片方だけがオクターブをまたぐ移調はできない
    let err = transpose("A o4 a&b", 0..8, 2, &opts()).unwrap_err();
    assert_eq!(err[0].code, "E0210");
}

#[test]
fn 零半音なら変えない() {
    let src = "A o4 c- d+ {c >c}4";
    let t = tr_all(src, 0);
    assert_eq!(t.text, src);
    assert_eq!(t.notes, 4);
}

#[test]
fn 方言のオクターブの向きに合わせる() {
    let src = "#dialect classic-reversed\nA o4 C D# e";
    let t = tr_all(src, 12);
    assert_eq!(t.text, "#dialect classic-reversed\nA o4 <c d+ e>");
    let before = compile(src);
    let after = compile(&t.text);
    assert_eq!(
        keys(&after),
        keys(&before)
            .into_iter()
            .map(|(tr, k)| (tr, k + 12))
            .collect::<Vec<_>>()
    );
    // classic では `c 4` のような空白も残る
    let src = "#dialect classic\nA o4 c 4 d# 8";
    assert_eq!(tr_all(src, 1).text, "#dialect classic\nA o4 c+ 4 e 8");
}

#[test]
fn 鍵盤の音を書き込む文字列() {
    let d = Dialect::PIKOPIKO;
    assert_eq!(note_text(60, None, 4, &d), Some(("c".into(), 4)));
    assert_eq!(note_text(61, Some(16), 4, &d), Some(("c+16".into(), 4)));
    assert_eq!(note_text(71, None, 4, &d), Some(("b".into(), 4)));
    assert_eq!(note_text(72, None, 4, &d), Some((">c".into(), 5)));
    assert_eq!(note_text(59, None, 4, &d), Some(("<b".into(), 3)));
    assert_eq!(note_text(84, Some(2), 4, &d), Some(("o6c2".into(), 6)));
    assert_eq!(note_text(12, None, 4, &d), Some(("o0c".into(), 0)));
    assert_eq!(note_text(11, None, 4, &d), None);
    assert_eq!(note_text(127, None, 9, &d), Some(("g".into(), 9)));
    let r = Dialect::CLASSIC_REVERSED;
    assert_eq!(note_text(72, None, 4, &r), Some(("<c".into(), 5)));
}

#[test]
fn 鍵盤の文字列を続けて書くと同じ音になる() {
    let d = Dialect::PIKOPIKO;
    let played = [60u8, 64, 67, 72, 71, 55, 84, 48];
    let mut octave = 4;
    let mut src = String::from("A o4 l8 ");
    for k in played {
        let (s, o) = note_text(k, None, octave, &d).unwrap();
        src.push_str(&s);
        src.push(' ');
        octave = o;
    }
    let got: Vec<u8> = keys(&compile(&src)).into_iter().map(|(_, k)| k).collect();
    assert_eq!(got, played);
}

#[test]
fn プリセットはすべて誤りも警告も出さない() {
    for p in PRESETS {
        let src = format!("{}\nA o4 l8 {} c d e r", p.definition(), p.select());
        let (song, diags) = pikopiko::compile_with_diagnostics(&src);
        assert!(song.is_some() && diags.is_empty(), "{src}\n{diags:?}");
    }
}

#[test]
fn プリセットの名前は種類ごとに重ならない() {
    for kind in [
        PresetKind::Env,
        PresetKind::Vib,
        PresetKind::Detune,
        PresetKind::Arp,
    ] {
        let names: Vec<&str> = presets::of_kind(kind).map(|p| p.name).collect();
        assert!(!names.is_empty());
        let mut sorted = names.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len(), "{kind:?}");
        for n in names {
            assert!(n
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));
            assert_ne!(n, "off");
            assert_eq!(presets::find(kind, n).unwrap().name, n);
        }
    }
    assert_eq!(
        presets::find(PresetKind::Env, "pluck")
            .unwrap()
            .definition(),
        "@env pluck = 15 13 11 9 7 5 4 3 2 1 0"
    );
}

/// 決定的な乱数（テストの再現性のため）。
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

#[test]
fn ランダムな曲でも音の高さだけがずれる() {
    let mut rng = Lcg(0x5eed);
    let notes = ["c", "d", "e", "f", "g", "a", "b", "c+", "d-", "b+", "c-"];
    let mut ok = 0;
    for _ in 0..300 {
        let mut src = String::from("A l8 o4 ");
        for _ in 0..(4 + rng.next(20)) {
            let item = match rng.next(12) {
                0 => ">".to_string(),
                1 => "<".to_string(),
                2 => format!("o{} ", 2 + rng.next(5)),
                3 => "r ".to_string(),
                4 => format!(
                    "[{} {} | {}]2 ",
                    notes[rng.next(11) as usize],
                    notes[rng.next(11) as usize],
                    notes[rng.next(11) as usize]
                ),
                5 => format!(
                    "{{{} {}}}4 ",
                    notes[rng.next(7) as usize],
                    notes[rng.next(7) as usize]
                ),
                6 => format!("{}^16 ", notes[rng.next(11) as usize]),
                7 => format!(
                    "{}&{} ",
                    notes[rng.next(7) as usize],
                    notes[rng.next(7) as usize]
                ),
                _ => format!("{} ", notes[rng.next(11) as usize]),
            };
            src.push_str(&item);
        }
        let Ok(before) = pikopiko::compile(&src) else {
            continue;
        };
        let n = rng.next(49) as i32 - 24;
        match transpose(&src, 0..src.chars().count(), n, &opts()) {
            Ok(t) => {
                let after = compile(&t.text);
                let want: Vec<(u8, u8)> = keys(&before)
                    .into_iter()
                    .map(|(tr, k)| (tr, (k as i32 + n) as u8))
                    .collect();
                assert_eq!(keys(&after), want, "n={n}\n{src}\n{}", t.text);
                assert_eq!(before.length_ticks, after.length_ticks);
                ok += 1;
            }
            Err(d) => assert!(
                d.iter()
                    .all(|d| ["E0304", "E0305", "E0210"].contains(&d.code)),
                "n={n}\n{src}\n{d:?}"
            ),
        }
    }
    assert!(ok > 100, "移調できた曲が少ない: {ok}");
}

// ---- カーソル位置のオクターブ（ステップ入力） ----

fn oct(src: &str) -> Option<u8> {
    // `|` の位置をカーソルとする
    let cursor = src.chars().position(|c| c == '|').unwrap();
    let src: String = src.chars().filter(|&c| c != '|').collect();
    pikopiko::composer::edit::octave_at(&src, cursor, &CompileOptions::default())
}

#[test]
fn octave_at_follows_octave_commands() {
    assert_eq!(oct("A c |"), Some(4));
    assert_eq!(oct("A o2 c > > d |"), Some(4));
    assert_eq!(oct("A o5 c < d |e > f"), Some(4));
    // 同じトラックの前の行から引き継ぐ。ほかのトラックの行は関係ない
    assert_eq!(oct("A o6 c\nB o1 c\nA d |"), Some(6));
    assert_eq!(oct("A o6 c\nB c |"), Some(4));
    // トラックの行でなければ None
    assert_eq!(oct("; |memo\nA c"), None);
    assert_eq!(oct("@env p = 15 |\nA c"), None);
    // 0〜9 に収める
    assert_eq!(oct("A o9 > > |"), Some(9));
}

#[test]
fn octave_at_runs_loops_macros_and_portamento() {
    // ループは回数分。最終周は | で抜ける（ここでは \ で書けないので `|` の代わりに `/` を使わず、
    // 脱出のある例は下で別に確かめる）
    assert_eq!(oct("A o3 [c >]2 d |"), Some(5));
    // マクロの中の変化も残る
    assert_eq!(oct("$up = > c\nA o4 $up $up d |"), Some(6));
    // ポルタメントの中の > も残る
    assert_eq!(oct("A o4 {c >c}4 d |"), Some(5));
    // カーソルがループの中なら 1 周目
    assert_eq!(oct("A o3 [c > d | e]3"), Some(4));
}

#[test]
fn octave_at_loop_break_stops_on_the_last_pass() {
    // [> c | > d]2 ：1 周目は > > 、2 周目は > だけ（| で抜ける）→ 4 + 3 = 7
    let src = "A o4 [> c | > d]2 e ";
    let cursor = src.chars().count();
    assert_eq!(
        pikopiko::composer::edit::octave_at(src, cursor, &CompileOptions::default()),
        Some(7)
    );
}

#[test]
fn octave_at_reads_the_dialect() {
    // classic-reversed では > が下げる
    let src = "#dialect classic-reversed\nA o4 > c ";
    let cursor = src.chars().count();
    assert_eq!(
        pikopiko::composer::edit::octave_at(src, cursor, &CompileOptions::default()),
        Some(3)
    );
}

#[test]
fn step_input_with_octave_at_plays_the_pressed_keys() {
    // 鍵盤の音を octave_at と note_text で続けて書き込むと、押した鍵どおりに鳴る
    let keys = [60u8, 64, 67, 72, 76, 59, 48, 84, 61, 60];
    let opts = CompileOptions::default();
    let mut src = String::from("A l8 ");
    for &k in &keys {
        let cursor = src.chars().count();
        let o = pikopiko::composer::edit::octave_at(&src, cursor, &opts).unwrap();
        let (t, _) = pikopiko::composer::edit::note_text(k, None, o, &Dialect::PIKOPIKO).unwrap();
        src.push_str(&t);
        src.push(' ');
    }
    let song = pikopiko::compile(&src).unwrap();
    let played: Vec<u8> = song
        .events
        .iter()
        .filter_map(|e| match e.kind {
            pikopiko::EventKind::NoteOn { key, .. } => Some(key),
            _ => None,
        })
        .collect();
    assert_eq!(played, keys, "{src}");
}

#[test]
fn octave_at_finds_the_end_of_multiline_loops() {
    // ループが行をまたぐときも、] の後ろなら回数分、中なら 1 周目
    assert_eq!(oct("A o3 [c >\nA d >]2 e |"), Some(7));
    assert_eq!(oct("A o3 [c >\nA d | >]2 e"), Some(4));
    // 入れ子のループ
    assert_eq!(oct("A o2 [[>]2 c]2 |"), Some(6));
    assert_eq!(oct("A o2 [[>]2 c |]2"), Some(4));
}

mod note_edits {
    use pikopiko::composer::edit::{
        delete_note, insert_note, notes, set_note_length, set_note_pitch, NoteEditError,
    };
    use pikopiko::{CompileOptions, PPQ};

    const Q: u64 = PPQ as u64; // 4 分音符
    const E: u64 = Q / 2; // 8 分音符
    const SRC: &str = "$v = v10\n$m = c8 d8\nA o4 l8 c d4 r2 [e f]2 $v g r4 c&c\nB r1 a $m";

    fn opts() -> CompileOptions<'static> {
        CompileOptions::default()
    }

    fn span_of(src: &str, track: &str, tick: u64) -> pikopiko::Span {
        notes(src, &opts())
            .into_iter()
            .find(|n| n.track_name == track && n.tick == tick)
            .unwrap()
            .span
    }

    #[test]
    fn lists_notes_with_editable_flag() {
        let ns = notes(SRC, &opts());
        let a: Vec<_> = ns
            .iter()
            .filter(|n| n.track_name == "A")
            .map(|n| (n.tick, n.key, n.editable))
            .collect();
        assert_eq!(
            a,
            [
                (0, 60, true),
                (E, 62, true),
                (E * 7, 64, false),
                (E * 8, 65, false),
                (E * 9, 64, false),
                (E * 10, 65, false),
                (E * 11, 67, true),
                (E * 14, 60, true),
            ]
        );
        // マクロの中の音符は書き換えられない
        assert!(ns
            .iter()
            .filter(|n| n.track_name == "B" && n.key != 69)
            .all(|n| !n.editable));
        assert_eq!(ns[0].ticks, E);
    }

    #[test]
    fn length_changes_keep_the_following_notes_in_place() {
        let d = span_of(SRC, "A", E);
        let o = opts();
        // 伸ばすと後ろの休符を縮める、休符を使い切ると消す
        assert_eq!(
            set_note_length(SRC, d, Q * 2, &o).unwrap(),
            SRC.replace("d4 r2", "d2 r4")
        );
        assert_eq!(
            set_note_length(SRC, d, Q * 3, &o).unwrap(),
            SRC.replace("d4 r2", "d2.")
        );
        // 縮めると後ろに休符を足す
        assert_eq!(
            set_note_length(SRC, d, E, &o).unwrap(),
            SRC.replace("d4 r2", "d8 r8 r2")
        );
        // 音長で書けない長さは表記上の tick で書く
        assert_eq!(
            set_note_length(SRC, d, 21 * 100, &o).unwrap(),
            SRC.replace("d4 r2", "d%100 r%380 r2")
        );
        // 後ろに休符がない・足りない
        let c = span_of(SRC, "A", 0);
        assert_eq!(set_note_length(SRC, c, Q, &o), Err(NoteEditError::NoRest));
        assert_eq!(
            set_note_length(SRC, d, Q * 4, &o),
            Err(NoteEditError::NoRest)
        );
        assert_eq!(
            set_note_length(SRC, d, 0, &o),
            Err(NoteEditError::BadLength)
        );
        assert_eq!(
            set_note_length(SRC, d, 7, &o),
            Err(NoteEditError::BadLength)
        );
    }

    #[test]
    fn delete_turns_the_note_into_a_rest() {
        let o = opts();
        let d = span_of(SRC, "A", E);
        assert_eq!(
            delete_note(SRC, d, &o).unwrap(),
            SRC.replace("d4 r2", "r4 r2")
        );
        assert_eq!(
            delete_note("A c d+8. e", span_of("A c d+8. e", "A", Q), &o).unwrap(),
            "A c r8. e"
        );
    }

    #[test]
    fn refuses_with_reasons() {
        let o = opts();
        assert_eq!(
            delete_note(SRC, span_of(SRC, "A", E * 7), &o),
            Err(NoteEditError::InLoop)
        );
        assert_eq!(
            delete_note(SRC, span_of(SRC, "B", Q * 5), &o),
            Err(NoteEditError::InMacro)
        );
        assert_eq!(
            delete_note(SRC, span_of(SRC, "A", E * 14), &o),
            Err(NoteEditError::Tied)
        );
        assert_eq!(
            set_note_length(SRC, span_of(SRC, "A", E * 14), Q, &o),
            Err(NoteEditError::Tied)
        );
        let roll = "A e1:8";
        assert_eq!(
            delete_note(roll, span_of(roll, "A", 0), &o),
            Err(NoteEditError::Grouped)
        );
        assert!(matches!(
            delete_note("A c x", pikopiko::Span::default(), &o),
            Err(NoteEditError::Invalid(_))
        ));
        assert_eq!(
            insert_note(SRC, "Z", 0, 60, Q, &o),
            Err(NoteEditError::NotFound)
        );
        assert_eq!(
            insert_note(SRC, "A", 0, 60, Q, &o),
            Err(NoteEditError::NoRest)
        );
    }

    #[test]
    fn pitch_changes_keep_the_length_and_restore_the_octave() {
        let o = opts();
        let d = span_of(SRC, "A", E);
        // 同じオクターブの中は音名だけ
        assert_eq!(
            set_note_pitch(SRC, d, 65, &o).unwrap(),
            SRC.replace("c d4 r2", "c f4 r2")
        );
        assert_eq!(
            set_note_pitch(SRC, d, 63, &o).unwrap(),
            SRC.replace("c d4 r2", "c d+4 r2")
        );
        // オクターブをまたぐときは前で変えて後ろで戻す
        assert_eq!(
            set_note_pitch(SRC, d, 74, &o).unwrap(),
            SRC.replace("c d4 r2", "c >d4< r2")
        );
        assert_eq!(
            set_note_pitch(SRC, d, 50, &o).unwrap(),
            SRC.replace("c d4 r2", "c <d4> r2")
        );
        assert_eq!(
            set_note_pitch(SRC, d, 98, &o).unwrap(),
            SRC.replace("c d4 r2", "c o7d4 o4 r2")
        );
        // 同じ高さなら変えない
        assert_eq!(set_note_pitch(SRC, d, 62, &o).unwrap(), SRC);
        // `^` で伸ばした音は、伸ばした分の後ろで戻す
        let ext = "A o4 c4^8 d";
        assert_eq!(
            set_note_pitch(ext, span_of(ext, "A", 0), 72, &o).unwrap(),
            "A o4 >c4^8< d"
        );
        // 移調 `k` があれば、書く高さから引く
        let k = "A k2 c4 d";
        assert_eq!(
            set_note_pitch(k, span_of(k, "A", 0), 64, &o).unwrap(),
            "A k2 d4 d"
        );
        // 繰り返し・マクロ・`&` の中は断る
        assert_eq!(
            set_note_pitch(SRC, span_of(SRC, "A", E * 7), 60, &o),
            Err(NoteEditError::InLoop)
        );
        assert_eq!(
            set_note_pitch(SRC, span_of(SRC, "B", Q * 5), 60, &o),
            Err(NoteEditError::InMacro)
        );
        assert_eq!(
            set_note_pitch(SRC, span_of(SRC, "A", E * 14), 62, &o),
            Err(NoteEditError::Tied)
        );
        assert_eq!(
            set_note_pitch(SRC, d, 200, &o),
            Err(NoteEditError::OutOfRange)
        );
    }

    #[test]
    fn insert_splits_a_rest_and_restores_the_octave() {
        let o = opts();
        // 休符の頭・中・終わり
        assert_eq!(
            insert_note(SRC, "A", E * 3, 72, E, &o).unwrap(),
            SRC.replace("d4 r2", "d4 >c8< r4.")
        );
        assert_eq!(
            insert_note(SRC, "A", E * 4, 84, E, &o).unwrap(),
            SRC.replace("d4 r2", "d4 r8 o6c8 o4 r4")
        );
        assert_eq!(
            insert_note(SRC, "B", Q, 40, Q * 3, &o).unwrap(),
            SRC.replace("B r1", "B r4 o2e2. o4")
        );
        // 移調 `k` があれば、書く高さから引く
        let k = "A k2 c r2.";
        assert_eq!(insert_note(k, "A", Q, 64, Q, &o).unwrap(), "A k2 c d4 r2");
        // 繰り返しの後ろの休符も、繰り返しの長さを数えて割れる
        assert_eq!(
            insert_note(SRC, "A", E * 12, 72, E, &o).unwrap(),
            SRC.replace("g r4", "g >c8< r8")
        );
        // 置いた結果を一覧で読める
        let t = insert_note(SRC, "B", 0, 60, 21 * 100, &o).unwrap();
        assert!(notes(&t, &o)
            .iter()
            .any(|n| n.track_name == "B" && n.tick == 0 && n.key == 60 && n.editable));
    }
}

/// 取扱説明書（`docs/guide/12-editors.md`）の音符の書き換えの例。
#[test]
fn note_edit_guide_example() {
    use pikopiko::composer::edit::{
        delete_note, insert_note, notes, set_note_length, set_note_pitch, NoteEditError,
    };
    use pikopiko::{CompileOptions, PPQ};
    let src = "A o4 l8 c d4 r2 [e f]2";
    let opts = CompileOptions::default();
    let list = notes(src, &opts);
    let d = &list[1];
    assert_eq!((d.tick, d.key, d.editable), (PPQ as u64 / 2, 62, true));
    assert_eq!(
        set_note_length(src, d.span, PPQ as u64 * 2, &opts).unwrap(),
        "A o4 l8 c d2 r4 [e f]2"
    );
    assert_eq!(
        set_note_pitch(src, d.span, 74, &opts).unwrap(),
        "A o4 l8 c >d4< r2 [e f]2"
    );
    assert_eq!(
        delete_note(src, d.span, &opts).unwrap(),
        "A o4 l8 c r4 r2 [e f]2"
    );
    assert_eq!(
        insert_note(src, "A", PPQ as u64 * 3 / 2, 72, PPQ as u64 / 2, &opts).unwrap(),
        "A o4 l8 c d4 >c8< r4. [e f]2"
    );
    assert_eq!(
        delete_note(src, list[2].span, &opts),
        Err(NoteEditError::InLoop)
    );
}
