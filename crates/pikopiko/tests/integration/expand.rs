use pikopiko::{compile, compile_with_diagnostics, EventKind, Song};

/// 表記上の tick（全音符 = 1920）から内部の tick への倍率。
const S: u64 = pikopiko::NOTATION_SCALE as u64;

/// 内部の tick を表記上の tick に直す（このテストの期待値は表記上の tick で書く）。
fn nt(tick: u64) -> u64 {
    assert_eq!(tick % S, 0, "tick {tick} が表記上の tick で割り切れない");
    tick / S
}

fn notes(song: &Song, track: u8) -> Vec<(u64, u8)> {
    song.events
        .iter()
        .filter(|e| e.track == track)
        .filter_map(|e| match e.kind {
            EventKind::NoteOn { key, .. } => Some((nt(e.tick), key)),
            _ => None,
        })
        .collect()
}

fn offs(song: &Song, track: u8) -> Vec<u64> {
    song.events
        .iter()
        .filter(|e| e.track == track && e.kind == EventKind::NoteOff)
        .map(|e| nt(e.tick))
        .collect()
}

fn err_codes(src: &str) -> Vec<&'static str> {
    compile(src).unwrap_err().iter().map(|d| d.code).collect()
}

#[test]
fn basic_timing_and_pitch() {
    let s = compile("A l8 o4 c d e").unwrap();
    assert_eq!(notes(&s, 0), [(0, 60), (240, 62), (480, 64)]);
    assert_eq!(offs(&s, 0), [240, 480, 720]);
    assert_eq!(s.length_ticks, 720 * S);
}

#[test]
fn tick_lengths() {
    // `%n` は表記上の tick（全音符 = 1920）
    let s = compile("A c%120 d%360 r%480 e").unwrap();
    assert_eq!(notes(&s, 0), [(0, 60), (120, 62), (960, 64)]);
    assert_eq!(offs(&s, 0), [120, 480, 1440]);
    let s = compile("A l%90 c d c4^%30").unwrap();
    assert_eq!(offs(&s, 0), [90, 180, 690]);
    // 7 連符・9 連符：内部の tick は割り切れる（40320 = 1920 × 21）
    let s = compile("A l28 c d e f g a b c4").unwrap();
    let ons: Vec<u64> = s
        .events
        .iter()
        .filter(|e| matches!(e.kind, EventKind::NoteOn { .. }))
        .map(|e| e.tick)
        .collect();
    assert_eq!(ons, [0, 1440, 2880, 4320, 5760, 7200, 8640, 10080]);
    assert_eq!(
        compile("A l36 c d e f g a b > c d").unwrap().length_ticks,
        10080
    );
}

#[test]
fn tick_length_errors() {
    assert_eq!(err_codes("A c%0"), ["E0302"]);
    assert_eq!(err_codes("A c%120."), ["E0302"]);
    assert_eq!(err_codes("A c%489601"), ["E0301"]);
    assert_eq!(err_codes("A %120"), ["E0212"]);
    assert_eq!(err_codes("A l%0 c"), ["E0302"]);
}

/// テンポのイベント（tick, 1/1000 BPM）。
fn tempos(song: &Song) -> Vec<(u64, u32)> {
    song.events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Tempo(t) => Some((e.tick, t)),
            _ => None,
        })
        .collect()
}

#[test]
fn decimal_tempo() {
    // 小数第 2 位まで、内部は 1/1000 BPM
    let s = compile("A t128.5 c t89.25 c t120.05 c t999.99 c t1 c").unwrap();
    let v: Vec<u32> = tempos(&s).iter().map(|t| t.1).collect();
    assert_eq!(v, [128_500, 89_250, 120_050, 999_990, 1_000]);
    assert_eq!(err_codes("A t120.123 c"), ["E0301"]);
    assert_eq!(err_codes("A t120. c"), ["E0202"]);
    assert_eq!(err_codes("A t0.5 c"), ["E0301"]);
    assert_eq!(err_codes("A t1000 c"), ["E0301"]);
}

#[test]
fn tempo_ramp() {
    // 4分音符の後から、全音符かけて 120 → 60。32 分音符（表記上 60 tick）ごとに段にする
    let s = compile("A t120 c4 t60,1 c1").unwrap();
    let t = tempos(&s);
    assert_eq!(t[0], (0, 120_000));
    let steps = &t[1..];
    // 全音符 = 32 区間。1〜31 段目が途中、32 段目（終わり）は曲の終わりなので置かない
    assert_eq!(steps.len(), 31);
    for (k, &(tick, v)) in steps.iter().enumerate() {
        let k = k as u64 + 1;
        assert_eq!(tick, 480 * S + k * 60 * S);
        assert_eq!(v as u64, 120_000 - 60_000 * k / 32);
    }
    // 終わりの後ろに音があれば、着く先のテンポを置く
    let s = compile("A t120 c4 t60,1 c1 c4").unwrap();
    assert_eq!(*tempos(&s).last().unwrap(), (2400 * S, 60_000));
    // 付点や tick の音長でも書ける
    assert!(compile("A t100 c4 t140,2. c1 t90,%480 c2").is_ok());
    // 区切りより短いときは、終わりで着く先のテンポにするだけ
    let s = compile("A t120 c4 t150,64 c4").unwrap();
    assert_eq!(tempos(&s), [(0, 120_000), ((480 + 30) * S, 150_000)]);
}

#[test]
fn tempo_ramp_is_cut_by_the_next_tempo() {
    // A の減速の途中で B の t90 が来たら、そこで打ち切る（その後は 90 のまま）
    let s = compile("A t60 c4 t120,1 c1 c4\nB r2 t90 c2^1").unwrap();
    let t = tempos(&s);
    let cut = 960 * S;
    assert!(t.iter().all(|&(tick, v)| tick <= cut || v == 90_000));
    assert!(t.contains(&(cut, 90_000)));
    // 減速の後半の段（cut 以降）は作らない
    assert!(t.iter().filter(|&&(tick, _)| tick > cut).count() == 0);
}

#[test]
fn tempo_ramp_errors() {
    // ループ点をまたぐとエラー
    assert_eq!(err_codes("A c4 t140,2 c4 * c2"), ["E0411"]);
    // ループ点から始まる・ループ点で終わるのはよい
    assert!(compile("A c4 * t140,2 c2 c2").is_ok());
    assert!(compile("A t140,2 c2 * c2").is_ok());
    assert_eq!(err_codes("A t140, c"), ["E0202"]);
    assert_eq!(err_codes("A t140,0 c"), ["E0302"]);
    assert_eq!(err_codes("A c, d"), ["E0101"]);
}

#[test]
fn octave_shift_up_is_higher() {
    let s = compile("A o4 c > c < < c").unwrap();
    let keys: Vec<u8> = notes(&s, 0).iter().map(|n| n.1).collect();
    assert_eq!(keys, [60, 72, 48]);
}

#[test]
fn dotted_and_default_dotted() {
    let s = compile("A c4. l8. c c.").unwrap();
    assert_eq!(
        notes(&s, 0).iter().map(|n| n.0).collect::<Vec<_>>(),
        [0, 720, 1080]
    );
    // l8. = 360, c. = 360 + 180
    assert_eq!(s.length_ticks, (1080 + 540) * S);
}

#[test]
fn gate_shortens_notes() {
    let s = compile("A q4 c4 d4").unwrap();
    assert_eq!(offs(&s, 0), [240, 720]);
}

#[test]
fn extend_and_tie_same_pitch_make_one_note() {
    let a = compile("A c4^8").unwrap();
    let b = compile("A c4&c8").unwrap();
    assert_eq!(notes(&a, 0), [(0, 60)]);
    assert_eq!(offs(&a, 0), [720]);
    assert_eq!(notes(&b, 0), [(0, 60)]);
    assert_eq!(offs(&b, 0), [720]);
}

#[test]
fn tie_different_pitch_is_legato() {
    let s = compile("A c4&e4").unwrap();
    assert_eq!(notes(&s, 0), [(0, 60), (480, 64)]);
    assert_eq!(offs(&s, 0), [960]); // 間で NoteOff しない
}

#[test]
fn extend_after_rest() {
    let s = compile("A r4^4 c").unwrap();
    assert_eq!(notes(&s, 0), [(960, 60)]);
}

#[test]
fn loops_and_break() {
    let s = compile("A l8 [c|d]3").unwrap();
    let keys: Vec<u8> = notes(&s, 0).iter().map(|n| n.1).collect();
    assert_eq!(keys, [60, 62, 60, 62, 60]);
}

#[test]
fn nested_loops() {
    let s = compile("A [[c]2 d]2").unwrap();
    assert_eq!(notes(&s, 0).len(), 6);
}

#[test]
fn macros_expand_and_keep_state() {
    let s = compile("$up = > c\nA o4 $up $up c").unwrap();
    let keys: Vec<u8> = notes(&s, 0).iter().map(|n| n.1).collect();
    assert_eq!(keys, [72, 84, 84]);
}

#[test]
fn macro_spans_point_to_definition() {
    let s = compile("$m = c\nA $m").unwrap();
    let on = s
        .events
        .iter()
        .find(|e| matches!(e.kind, EventKind::NoteOn { .. }))
        .unwrap();
    assert_eq!(on.span.line, 1);
    assert_eq!(on.span.col, 6);
}

#[test]
fn multiple_tracks_and_length() {
    let s = compile("A c1\nB c4").unwrap();
    assert_eq!(s.tracks, ["A", "B"]);
    assert_eq!(s.length_ticks, 1920 * S);
    assert_eq!(notes(&s, 1), [(0, 60)]);
}

#[test]
fn tempo_and_tone_events() {
    let s = compile("A t150 @3 c").unwrap();
    assert_eq!(s.events[0].kind, EventKind::Tempo(150_000));
    assert_eq!(s.events[1].kind, EventKind::Tone(3));
}

#[test]
fn note_off_comes_before_note_on_at_same_tick() {
    let s = compile("A c c").unwrap();
    let kinds: Vec<_> = s.events.iter().map(|e| (e.tick, e.kind)).collect();
    assert_eq!(kinds[1], (480 * S, EventKind::NoteOff));
    assert!(matches!(kinds[2], (t, EventKind::NoteOn { .. }) if t == 480 * S));
}

#[test]
fn velocity_follows_volume() {
    let s = compile("A v5 c").unwrap();
    assert_eq!(s.events[0].kind, EventKind::NoteOn { key: 60, vel: 5 });
}

#[test]
fn semantic_errors() {
    assert_eq!(err_codes("A $x"), ["E0401"]);
    assert_eq!(err_codes("$a = $b\n$b = $a\nA $a"), ["E0402"]);
    assert_eq!(err_codes("A o9 > c"), ["E0305"]);
    assert_eq!(err_codes("A o0 < c"), ["E0305"]);
    assert_eq!(err_codes("A o9 g+"), ["E0304"]);
    assert!(compile("A o0 c- o9 g").is_ok()); // 11 と 127
    assert_eq!(err_codes("A ^4"), ["E0204"]);
    assert_eq!(err_codes("A & c"), ["E0210"]);
    assert_eq!(err_codes("A c &"), ["E0210"]);
    assert_eq!(err_codes("A c & r"), ["E0210"]);
    // 既定音長 1 tick に付点は付けられない
    assert_eq!(err_codes("A l1920 c."), ["E0302"]);
}

#[test]
fn undefined_macro_suggests_similar_name() {
    let d = compile("$riff = c\nA $rif").unwrap_err();
    let e = d.iter().find(|d| d.code == "E0401").unwrap();
    assert_eq!(e.suggestion.as_deref(), Some("$riff"));
    let d = compile("$riff = c\nA $zzzzzz").unwrap_err();
    assert!(d
        .iter()
        .find(|d| d.code == "E0401")
        .unwrap()
        .suggestion
        .is_none());
}

#[test]
fn errors_inside_loops_are_reported_once() {
    assert_eq!(err_codes("A [$x]8"), ["E0401"]);
}

#[test]
fn unused_macro_is_a_warning_only() {
    let (song, d) = compile_with_diagnostics("$u = c\nA d");
    assert!(song.is_some());
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].code, "W0101");
}

#[test]
fn explosive_expansion_is_rejected() {
    assert_eq!(err_codes("A [[[[c]255]255]255]255"), ["E0404"]);
    assert_eq!(err_codes("A [[[[r]255]255]255]255"), ["E0404"]);
}

#[test]
fn empty_song_compiles() {
    let s = compile("").unwrap();
    assert!(s.events.is_empty());
    assert_eq!(s.length_ticks, 0);
}
