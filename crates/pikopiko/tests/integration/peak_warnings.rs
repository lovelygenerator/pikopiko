//! 書き出した音の音割れの警告（W0124、`report::song::peak_warnings`）と、fm4 の帰還 7 の警告（W0123）。
#![cfg(feature = "fm4")]

use pikopiko::report::song::peak_warnings;
use pikopiko::synth::compile;

fn render(song: &pikopiko::Song) -> Vec<[f32; 2]> {
    let synth = pikopiko::synth::create_for_song(pikopiko::synth::all(), song, 44_100);
    pikopiko::render_to_vec_with(song, 44_100, synth)
}

#[test]
fn clipping_sections_are_warned_at_a_note() {
    // 5 チャンネルで同じ音を v15 で重ねると ±1 に届く。2 つ目の区間（@mark）だけで重ねる
    let src = "#synth fm4\n\
               A t120 @7 v8 c1 @mark loud c1\n\
               B @7 v15 r1 c1\nC @7 v15 r1 c1\nD @7 v15 r1 c1\nE @7 v15 r1 c1";
    let (song, d) = compile(src);
    assert!(d.is_empty(), "{d:?}");
    let song = song.unwrap();
    let w = peak_warnings(&song, &render(&song), 44_100);
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0].code, "W0124");
    // 位置は 2 つ目の区間の音符（2 行目以降）
    assert!(w[0].span.line >= 2, "{:?}", w[0].span);
    let en = w[0].message_in("en");
    assert!(en.contains("loud") && en.contains("bar 2"), "{en}");
    // 小さい音は警告しない
    let (song, _) = compile("#synth fm4\nA t120 @7 v12 c1 c1");
    let song = song.unwrap();
    assert!(peak_warnings(&song, &render(&song), 44_100).is_empty());
}

#[test]
fn feedback_seven_in_the_song_is_warned_but_not_in_the_library() {
    let fm = "@fm x = 4 7 / 31 0 0 6 0 18 0 1 0 0 / 31 2 0 6 1 2 0 1 0 0 / 31 0 0 6 0 26 0 2 3 0 / 31 2 0 6 1 8 0 1 3 0";
    let (_, d) = compile(&format!("#synth fm4\n{fm}\nA @fm x c"));
    assert_eq!(d.iter().map(|d| d.code).collect::<Vec<_>>(), ["W0123"]);
    // 音色集のスネアは帰還 7 だが、読み込んだ側なので警告しない
    let (_, d) = compile("#synth fm4\n#include \"@fm4/snare\"\nA $fm4_snare o1 a");
    assert!(d.is_empty(), "{d:?}");
}
