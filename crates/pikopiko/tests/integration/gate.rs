//! tick で切り詰めるゲート `q%n`。

use pikopiko::{compile, EventKind, NOTATION_SCALE};

const S: u64 = NOTATION_SCALE as u64;

/// トラック 0 の (NoteOn の tick, NoteOff の tick) の並び。
fn notes(src: &str) -> Vec<(u64, u64)> {
    let song = compile(src).unwrap();
    let mut out = Vec::new();
    let mut on = None;
    for e in song.events.iter().filter(|e| e.track == 0) {
        match e.kind {
            EventKind::NoteOn { .. } => on = Some(e.tick),
            EventKind::NoteOff => out.push((on.take().unwrap(), e.tick)),
            _ => {}
        }
    }
    out
}

fn codes(src: &str) -> Vec<&'static str> {
    match compile(src) {
        Ok(_) => Vec::new(),
        Err(d) => d.iter().map(|d| d.code).collect(),
    }
}

#[test]
fn cuts_the_end_by_ticks() {
    // 4分音符 = 表記上 480 tick
    assert_eq!(notes("A q%30 c4 d4"), [(0, 450 * S), (480 * S, 930 * S)]);
    // q%0 は切らない（既定と同じ）
    assert_eq!(notes("A q%0 c4"), notes("A c4"));
}

#[test]
fn ratio_first_then_ticks() {
    // q6：480 × 6/8 = 360、そこから 60 引いて 300
    assert_eq!(notes("A q6 q%60 c4"), [(0, 300 * S)]);
    // 順番を変えても同じ（別々の状態）
    assert_eq!(notes("A q%60 q6 c4"), [(0, 300 * S)]);
    // q を書き直しても q%n は残る
    assert_eq!(notes("A q%60 q6 q8 c4"), [(0, 420 * S)]);
}

#[test]
fn too_much_cut_keeps_one_tick() {
    // 16分音符（120）から 1000 引くと負なので、表記上 1 tick で鳴らす
    assert_eq!(notes("A q%1000 c16"), [(0, S)]);
}

#[test]
fn applies_to_the_end_of_a_tie() {
    // & でつないだ全体（480 + 480）の終わりだけ切る
    assert_eq!(notes("A q%30 c4&c4"), [(0, 930 * S)]);
}

#[test]
fn written_after_a_note_does_not_change_it() {
    // 音の後に書いた q・q%n は、その前の音に効かない（次の音から効く）
    assert_eq!(notes("A q6 c4 q8 c4"), [(0, 360 * S), (480 * S, 960 * S)]);
    assert_eq!(notes("A c4 q%60 c4"), [(0, 480 * S), (480 * S, 900 * S)]);
    // 次の音がなくても同じ
    assert_eq!(notes("A q4 c4 q8"), [(0, 240 * S)]);
    // ポルタメントも同じ（和音も同じ道を通る）
    assert_eq!(
        notes("A q6 {c e}4 q8 c4"),
        [(0, 360 * S), (480 * S, 960 * S)]
    );
}

#[test]
fn extend_keeps_the_value_of_the_note() {
    // ^ は音を書かないので、^ の後に書いた q は次の音から効く
    assert_eq!(
        notes("A q4 c4^4 q8 c4"),
        [(0, 480 * S), (960 * S, 1440 * S)]
    );
}

#[test]
fn portamento_moves_while_sounding() {
    let frames = |src: &str| {
        compile(src)
            .unwrap()
            .events
            .iter()
            .find_map(|e| match e.kind {
                EventKind::Portamento { frames, .. } => Some(frames),
                _ => None,
            })
            .unwrap()
    };
    // 120 BPM の 4分音符 0.5 秒 = 30 フレーム。半分（240 tick）切ると 15 フレーム
    assert_eq!(frames("A t120 {c e}4"), 30);
    assert_eq!(frames("A t120 q%240 {c e}4"), 15);
}

#[test]
fn errors() {
    assert_eq!(codes("A q%1921 c"), ["E0301"]);
    // 空白を挟むと `q` の値がなく、`%30` はどのコマンドにも付かない
    assert_eq!(codes("A q %30 c"), ["E0202", "E0212"]);
}
