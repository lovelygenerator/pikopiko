//! 波形メモリの波形（`@wave`）。解析・展開の診断と、`Player`・バイナリ（拡張ヘッダーの波形表と
//! `WAVE` 命令）が SCC の波形メモリを書き換えることを確かめる。
#![cfg(feature = "scc")]

use std::sync::Arc;

use pikopiko::export::binary::encode;
use pikopiko::synth::scc::{scc_config, SccSynth};
use pikopiko::synth::{compile as compile_all, player};
use pikopiko::{Command, EventKind, Song};
use pikopiko_runtime::binary::{DecodeError, Sequencer};
use pikopiko_runtime::synth::common::builtin_wave;

const SR: u32 = 22_050;

fn codes(src: &str) -> Vec<&'static str> {
    compile_all(src).1.iter().map(|d| d.code).collect()
}

fn compile(src: &str) -> Song {
    // 警告（使われていない定義・トラックの長さの違い）は気にしない。エラーだけを見る
    let (song, d) = compile_all(src);
    song.unwrap_or_else(|| panic!("{d:?}"))
}

/// 内蔵の波形 `tone` と同じ値の `@wave` の定義行。
fn def(name: &str, tone: u8) -> String {
    let v: Vec<String> = builtin_wave(tone).iter().map(|v| v.to_string()).collect();
    format!("@wave {name} = {}", v.join(" "))
}

fn render(song: Song, frames: usize, loops: Option<u32>) -> Vec<[f32; 2]> {
    let mut p = player(Arc::new(song), SR);
    if let Some(n) = loops {
        p.handle(Command::SetLooping(true));
        p.handle(Command::SetLoopLimit(Some(n)));
    }
    let mut out = vec![[0.0f32; 2]; frames];
    p.render(&mut out);
    out
}

#[test]
fn wave_is_defined_and_selected() {
    let src = format!(
        "#synth scc\n{}\n{}\nA @wave a c4 @wave b d4 @wave a e4",
        def("a", 2),
        def("b", 1)
    );
    let song = compile(&src);
    assert_eq!(song.waves.len(), 2);
    assert_eq!(&song.waves[0], builtin_wave(2));
    assert_eq!(&song.waves[1], builtin_wave(1));
    let sel: Vec<u8> = song
        .events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Wave(i) => Some(i),
            _ => None,
        })
        .collect();
    assert_eq!(sel, [0, 1, 0]);
}

#[test]
fn diagnostics() {
    let v31 = vec!["0"; 31].join(" ");
    let v32 = vec!["0"; 32].join(" ");
    // 数が足りない／多い、数でない、範囲外、未定義、重複、使われていない
    assert_eq!(
        codes(&format!("#synth scc\n@wave w = {v31}\nA @wave w c")),
        ["E0223"]
    );
    assert_eq!(
        codes(&format!("#synth scc\n@wave w = {v32} 0\nA @wave w c")),
        ["E0223"]
    );
    assert_eq!(
        codes(&format!("#synth scc\n@wave w = x {v31}\nA @wave w c")),
        ["E0223"]
    );
    assert_eq!(
        codes(&format!("#synth scc\n@wave w = 128 {v31}\nA @wave w c")),
        ["E0301"]
    );
    assert_eq!(
        codes(&format!("#synth scc\n@wave w = -129 {v31}\nA @wave w c")),
        ["E0301"]
    );
    assert_eq!(codes("#synth scc\nA @wave nothing c"), ["E0409"]);
    assert_eq!(
        codes(&format!(
            "#synth scc\n@wave w = {v32}\n@wave w = {v32}\nA @wave w c"
        )),
        ["E0410"]
    );
    assert_eq!(
        codes(&format!("#synth scc\n@wave w = {v32}\nA c")),
        ["W0105"]
    );
    // 値の範囲の端は書ける
    assert!(codes(&format!(
        "#synth scc\n@wave w = -128 127 {}\nA @wave w c",
        vec!["0"; 30].join(" ")
    ))
    .is_empty());
}

#[test]
fn a_wave_equal_to_a_builtin_tone_sounds_the_same() {
    let by_tone = compile("#synth scc\nA t150 @2 l8 [c e g >c<]2");
    let by_wave = compile(&format!(
        "#synth scc\n{}\nA t150 @wave w l8 [c e g >c<]2",
        def("w", 2)
    ));
    let a = render(by_tone, SR as usize, None);
    let b = render(by_wave, SR as usize, None);
    assert!(a.iter().any(|f| f[0].abs() > 0.01));
    assert_eq!(a, b);
    // 既定（矩形波）とは違う音になる
    let default = render(
        compile("#synth scc\nA t150 l8 [c e g >c<]2"),
        SR as usize,
        None,
    );
    assert_ne!(a, default);
}

/// 音色 `@n` と波形 `@wave` は、あとから書いたほうが波形メモリに残る。
#[test]
fn the_later_of_tone_and_wave_wins() {
    let tone_last = compile(&format!(
        "#synth scc\n{}\nA t150 @wave w @3 l8 c e",
        def("w", 2)
    ));
    let plain = compile("#synth scc\nA t150 @3 l8 c e");
    assert_eq!(render(tone_last, 4000, None), render(plain, 4000, None));
    let wave_last = compile(&format!(
        "#synth scc\n{}\nA t150 @3 @wave w l8 c e",
        def("w", 2)
    ));
    let by_tone = compile("#synth scc\nA t150 @2 l8 c e");
    assert_eq!(render(wave_last, 4000, None), render(by_tone, 4000, None));
}

const LOOP_SONGS: &[&str] = &[
    "A t240 @wave a l8 c d * @wave b e f @wave a g\nB @wave b c4 * c4 r4 c4",
    "A t240 l8 @wave a c d * e f\nB @3 @wave b c4 * @wave a c4",
];

fn with_defs(body: &str) -> String {
    format!("#synth scc\n{}\n{}\n{body}", def("a", 2), def("b", 1))
}

#[test]
fn binary_matches_the_player_including_the_loop_restore_block() {
    for body in LOOP_SONGS {
        let src = with_defs(body);
        let song = compile(&src);
        let bytes = encode(&song).unwrap();
        let frames = SR as usize * 6;
        let want = render(song.clone(), frames, Some(2));
        let mut seq = Sequencer::<26>::new(&bytes, SR).unwrap();
        seq.set_looping(true);
        seq.set_loop_limit(Some(2));
        let mut synth = SccSynth::new(scc_config(song.primary_synth()), SR, song.tracks.len());
        let mut got = vec![[0.0f32; 2]; frames];
        for chunk in got.chunks_mut(333) {
            seq.render(&mut synth, chunk);
        }
        assert!(want.iter().any(|f| f[0].abs() > 0.01));
        assert_eq!(want, got, "{body}");
    }
}

#[test]
fn binary_header_has_a_required_wave_block() {
    let song = compile(&with_defs("A @wave a c4 @wave b d4"));
    let bytes = encode(&song).unwrap();
    // 版 1 と flags（ビット 3 = 拡張ヘッダーあり）
    assert_eq!(bytes[0], 0x18);
    let seq = Sequencer::<26>::new(&bytes, SR).unwrap();
    let h = seq.header();
    assert_eq!((h.waves, h.extensions), (2, 1));
    // 波形を使わない曲は今までと同じ（拡張ヘッダーなし）
    let plain = encode(&compile("#synth scc\nA c4")).unwrap();
    assert_eq!(plain[0], 0x10);
    let seq = Sequencer::<26>::new(&plain, SR).unwrap();
    assert_eq!((seq.header().waves, seq.header().extensions), (0, 0));
}

#[test]
fn bad_wave_data_is_refused() {
    let song = compile(&with_defs("A @wave a c4"));
    let good = encode(&song).unwrap();
    // 波形表のブロックを探す（拡張ヘッダー：数 1、番号 0x81、長さ、個数 1、32 バイト）
    let at = good
        .windows(4)
        .position(|w| w == [1, 0x81, 33, 1])
        .expect("波形表のブロック");
    // 個数 0
    let mut b = good.clone();
    b[at + 3] = 0;
    assert_eq!(
        Sequencer::<26>::new(&b, SR).err(),
        Some(DecodeError::Header)
    );
    // 個数とブロックの長さが合わない
    let mut b = good.clone();
    b[at + 3] = 2;
    assert_eq!(
        Sequencer::<26>::new(&b, SR).err(),
        Some(DecodeError::Header)
    );
    // 命令の番号が表の外
    let mut b = good.clone();
    let op = good.iter().rposition(|&x| x == 0xee).expect("WAVE 命令");
    b[op + 1] = 1;
    assert!(Sequencer::<26>::new(&b, SR).is_err());
}

#[test]
fn seek_restores_the_selected_wave() {
    // 2 小節目の頭から鳴らした音は、波形を選んだあとで最初から鳴らした音と同じ
    let late = compile(&with_defs("A @wave a t120 r1 c1"));
    let early = compile(&with_defs("A @wave a t120 c1"));
    let mut p = player(Arc::new(late), SR);
    p.handle(Command::Seek(pikopiko::WHOLE_TICKS as u64));
    let mut got = vec![[0.0f32; 2]; 4000];
    p.render(&mut got);
    let want = render(early, 4000, None);
    assert!(want.iter().any(|f| f[0].abs() > 0.01));
    assert_eq!(got, want);
}

#[test]
fn too_many_waves_are_refused_by_the_encoder() {
    // MML からは作れない（コンパイラが 255 個で止める）ので、`Song` を直接ふくらませる
    let mut song = compile("#synth scc\nA c4");
    song.waves = vec![[0i8; pikopiko_runtime::WAVE_LEN]; 256];
    assert_eq!(
        encode(&song),
        Err(pikopiko::export::binary::EncodeError::TooManyWaves(256))
    );
    song.waves.truncate(255);
    assert!(encode(&song).is_ok());
}

#[test]
fn shared_wave_memory_is_restored_after_an_sfx() {
    use pikopiko::synth::{self, Scope};
    use pikopiko::SfxChannels;
    use pikopiko_runtime::interrupt::Interrupt;
    use pikopiko_runtime::synth::scc::SccConfig;
    // 4・5 トラック目（D・E）が波形メモリを共有する。BGM の D が波形 a を書き、E は休む。
    // 効果音が E に波形 b を書いても、終わったら共有しているメモリは BGM の a に戻る
    let bgm = compile(&with_defs(
        "A %share=1 r1 r1\nB r1 r1\nC r1 r1\nD @wave a o4 c1 c1\nE r1 r1",
    ));
    let fx = compile(&format!(
        "#synth scc\n{}\nA t240 @wave b o5 l16 c c",
        def("b", 1)
    ));
    let bgm_bin = encode(&bgm).unwrap();
    let fx_bin = encode(&fx).unwrap();
    let mut scc = SccSynth::new(SccConfig::default(), SR, 5);
    let mut seq = Sequencer::<5>::new(&bgm_bin, SR).unwrap();
    let mut fx_seq = Sequencer::<1>::new(&fx_bin, SR).unwrap();
    let mut ints = Interrupt::<5, 8>::new();
    let spec = synth::find(synth::ALL, "scc").unwrap();
    for (i, prm) in spec.params.iter().enumerate() {
        ints.set_param_info(i as u8, prm.default, prm.scope == Scope::Synth);
    }
    ints.set_default_tone(bgm.default_tone);
    let mut buf = vec![[0.0f32; 2]; 500];
    ints.render(&mut scc, &mut seq, &mut [&mut fx_seq], &mut buf);
    assert_eq!(
        scc.wave(3),
        Some(builtin_wave(2)),
        "BGM の波形 a（のこぎり）"
    );
    ints.start(&mut scc, 0, 1, SfxChannels::new(&[4]), 0, fx.default_tone)
        .unwrap();
    ints.render(&mut scc, &mut seq, &mut [&mut fx_seq], &mut buf);
    assert_eq!(
        scc.wave(3),
        Some(builtin_wave(1)),
        "効果音の波形 b が共有のメモリに入る"
    );
    let mut rest = vec![[0.0f32; 2]; SR as usize / 2];
    ints.render(&mut scc, &mut seq, &mut [&mut fx_seq], &mut rest);
    assert_eq!(ints.borrowed(), 0, "効果音は終わっている");
    assert_eq!(scc.wave(3), Some(builtin_wave(2)), "BGM の波形 a に戻る");
}

/// 波形メモリを持たない音源で `@wave` を使うと、曲で最初の 1 か所だけ W0116。持つ音源では出ない。
#[test]
fn wave_on_a_synth_without_wave_memory_warns_once() {
    let vals = ["0"; 32].join(" ");
    let src = |synth: &str| format!("#synth {synth}\n@wave w = {vals}\nA @wave w c4 @wave w d4");
    let w = |synth: &str| {
        pikopiko::compile_with_diagnostics(&src(synth))
            .1
            .iter()
            .filter(|d| d.code == "W0116")
            .count()
    };
    assert_eq!(w("ay"), 1);
    assert_eq!(w("buzzer"), 1);
    assert_eq!(w("scc"), 0);
    assert_eq!(w("dmg"), 0);
    assert_eq!(w("basic"), 0);
}
