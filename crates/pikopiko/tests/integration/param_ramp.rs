//! パラメータを時間で動かす `%名前=値,音長`。

use pikopiko::{compile, compile_with_diagnostics, EventKind, Song, NOTATION_SCALE};

const S: u64 = NOTATION_SCALE as u64;

/// (表記上の tick, トラック, パラメータの番号, 値)
fn params(song: &Song) -> Vec<(u64, u8, u16, u32)> {
    song.events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Param { id, value } => Some((e.tick / S, e.track, id, value)),
            _ => None,
        })
        .collect()
}

fn codes(src: &str) -> Vec<&'static str> {
    compile_with_diagnostics(src)
        .1
        .iter()
        .map(|d| d.code)
        .collect()
}

#[test]
fn ramps_in_64th_note_steps_from_the_current_value() {
    // AY のノイズの周期（%noise、0〜31、トラック単位ではなく音源全体）を 0 から 16 へ 4 分音符かけて
    let s = compile("#synth ay\nA %noise=0 c4 %noise=16,4 c4 c4").unwrap();
    let p = params(&s);
    // 始まりの値（書いた %noise=0）、64 分音符（表記上 30 tick）ごとの段、終わりで 16
    assert_eq!(p[0], (0, 0, 3, 0));
    let steps: Vec<(u64, u32)> = p[1..].iter().map(|&(t, _, _, v)| (t, v)).collect();
    assert_eq!(
        steps,
        [
            (510, 1),
            (540, 2),
            (570, 3),
            (600, 4),
            (630, 5),
            (660, 6),
            (690, 7),
            (720, 8),
            (750, 9),
            (780, 10),
            (810, 11),
            (840, 12),
            (870, 13),
            (900, 14),
            (930, 15),
            (960, 16),
        ]
    );
}

#[test]
fn starts_from_the_default_and_skips_unchanged_steps() {
    // AY の %env_period の既定値から。値の変わらない段は置かない
    let s = compile("#synth ay\nA %env_period=3,1 c1 c1").unwrap();
    let p = params(&s);
    assert!(p.windows(2).all(|w| w[0].3 != w[1].3), "{p:?}");
    assert_eq!(p.last().unwrap(), &(1920, 0, 2, 3));
}

#[test]
fn a_later_write_cuts_the_ramp() {
    let s = compile("#synth ay\nA %noise=0 %noise=31,1 c4 %noise=5 c2.").unwrap();
    let p = params(&s);
    // 4 分音符（480）で %noise=5 が来たら打ち切り、着く先の 31 は置かない
    assert!(p.iter().all(|&(t, ..)| t <= 480), "{p:?}");
    assert_eq!(p.last().unwrap(), &(480, 0, 3, 5));
    assert!(p.iter().all(|&(.., v)| v != 31));
}

#[test]
fn track_params_ramp_per_track_and_synth_params_across_tracks() {
    // %pan はトラック単位：B の書き込みは A の変化を打ち切らない
    let s = compile("#synth ay\nA %pan=0 %pan=16,2 c2\nB %pan=8 c4 %pan=4 c4").unwrap();
    let a: Vec<_> = params(&s).into_iter().filter(|p| p.1 == 0).collect();
    assert_eq!(a.last().unwrap(), &(960, 0, 4, 16));
    // %noise は音源全体：B の書き込みで A の変化が止まる
    let s = compile("#synth ay\nA %noise=0 %noise=31,2 c2\nB c4 %noise=2 c4").unwrap();
    let p = params(&s);
    assert!(
        p.iter().filter(|q| q.1 == 0).all(|&(t, ..)| t < 480),
        "{p:?}"
    );
    // 音源全体の値は、別のトラックで書いた値から始まる
    let s = compile("#synth ay\nA %noise=20 c4\nB r4 %noise=24,4 c4").unwrap();
    let b: Vec<_> = params(&s).into_iter().filter(|p| p.1 == 1).collect();
    assert_eq!(b[0], (600, 1, 3, 21));
}

#[test]
fn chained_ramps_and_zero_length() {
    let s = compile("#synth ay\nA %noise=0 %noise=8,4 c4 %noise=0,4 c4").unwrap();
    let p = params(&s);
    assert!(p.contains(&(480, 0, 3, 8)), "{p:?}");
    assert_eq!(p.last().unwrap(), &(960, 0, 3, 0));
    // tick で書いた長さも使える
    let s = compile("#synth ay\nA %noise=0,%60 c4").unwrap();
    assert_eq!(params(&s).last().unwrap(), &(60, 0, 3, 0));
}

#[test]
fn a_ramp_written_again_at_the_same_position_is_cut_off() {
    // 続けて書いた 2 つ目の変化が 1 つ目を始まりで打ち切る（交互に混ざらない）。1 つ目は W0112
    let src = "#synth ay\nA %noise=0 %noise=31,4 %noise=8,4 c4 c4";
    let s = compile(src).unwrap();
    let p = params(&s);
    assert!(
        p.windows(2).all(|w| w[0].3 <= w[1].3),
        "0 から 8 へ上がるだけ：{p:?}"
    );
    assert_eq!(p.last().unwrap(), &(480, 0, 3, 8));
    assert!(p.iter().all(|&(.., v)| v <= 8), "{p:?}");
    assert_eq!(codes(src), ["W0112"]);
    // 同じ位置で後に書いた値も打ち切る（変化は置かず、書いた値のまま）
    let src = "#synth ay\nA %noise=31,4 %noise=5 c4 c4";
    assert_eq!(params(&compile(src).unwrap()), [(0, 0, 3, 5)]);
    assert_eq!(codes(src), ["W0112"]);
    // 前に書いた値は始まりの値で、打ち切らない。音符の後ろに書いた変化はつながる
    assert!(codes("#synth ay\nA %noise=0 %noise=31,4 c4 %noise=0,4 c4").is_empty());
}

#[test]
fn errors() {
    // 範囲外の目標
    assert_eq!(codes("#synth ay\nA %noise=99,4 c"), ["E0301"]);
    // `,` の後に音長がない
    assert_eq!(codes("#synth ay\nA %noise=9, c"), ["E0202"]);
    // ループ点をまたぐ
    assert_eq!(codes("#synth ay\nA c4 %noise=9,2 c4 * c2"), ["E0412"]);
    // ループ点の前で終わる・ループ点から始めるならよい
    assert!(codes("#synth ay\nA %noise=9,4 c4 * %noise=0,4 c4").is_empty());
    // 知らないパラメータ
    assert_eq!(codes("#synth ay\nA %nois=9,4 c"), ["E0504"]);
}
