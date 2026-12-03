//! チップの音源をトラックのミキサーに通す（`%mix.名前`・`#bus`・`#out`）。ミキサーの値を書かない曲は
//! 今までと同じ音（ほかのテストのハッシュとバイナリの一致が見張る）、書いた曲だけチャンネルごとの音が
//! ミキサーを通ることを確かめる。
#![cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]

use std::sync::Arc;

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, d) = pikopiko::synth::compile(src);
    assert!(d.is_empty(), "{d:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn energy(v: &[[f32; 2]], c: usize) -> f32 {
    v.iter().map(|f| f[c] * f[c]).sum()
}

const SONG: &str = "#synth ay\nA t120 o4 l4 c e g e\nB o3 l2 c g";

/// 音源の一覧には、自分のパラメータの後ろにミキサーの値が並び、`pan` と重なる値は `mix.pan`。
#[test]
fn chip_lists_the_mixer_values() {
    let ay = &pikopiko::synth::AY_3_8912;
    let pan = ay.param_index("pan").unwrap();
    let mix = ay.param_index("mix.pan").unwrap();
    assert!(pan < mix);
    assert!(ay.param_index("fader").unwrap() > pan);
}

/// `%mix.fader` でチャンネルの音量が下がる。チップの `%pan` は今までどおり音源のパン。
#[test]
fn mixer_values_change_the_channel() {
    let plain = render(SONG);
    let quiet = render(&SONG.replace("A t120", "A t120 %mix.fader=50"));
    let ratio = energy(&quiet, 0) / energy(&plain, 0);
    assert!(ratio < 0.9 && ratio > 0.05, "{ratio}");
    // ミキサーのパンで左へ寄せる（等パワー）
    let left = render(
        &SONG
            .replace("A t120", "A t120 %mix.pan=0")
            .replace("B o3", "B %mix.pan=0 o3"),
    );
    assert!(
        energy(&left, 1) < 1e-6 * energy(&left, 0),
        "right side is silent"
    );
}

/// バスは音源のチャンネルの数（AY は 3）を超えて足せ、バスの値が効く。
#[test]
fn chip_buses_go_beyond_the_channels() {
    let src = "#synth ay\n#bus glue %fader=0\nA t120 %bus=glue o4 l4 c e g e\nB %bus=glue o3 l2 c g\nC @1 l8 [c r]4";
    let (song, d) = pikopiko::synth::compile(src);
    assert!(d.is_empty(), "{d:?}");
    let song = song.unwrap();
    assert_eq!(song.tracks, ["A", "B", "C", "#glue"]);
    let pcm = pikopiko::synth::render(&song, SR, 0);
    // A・B はバスの fader 0 で消え、C だけが鳴る
    let only_c = render("#synth ay\nA t120 r1\nB r1\nC @1 l8 [c r]4");
    let (a, b) = (energy(&pcm, 0), energy(&only_c, 0));
    assert!((a - b).abs() < 0.05 * b, "{a} vs {b}");
}

/// 出口も使え、つなぐと全体と出口を足した音が、つながないときの音に戻る。
#[test]
fn chip_outs_split_from_the_main_mix() {
    let src = "#synth ay\n#out lead\nA t120 %bus=lead o4 l4 c e g e\nB o3 l2 c g";
    let song = Arc::new(pikopiko::synth::compile(src).0.unwrap());
    let n = 12_000;
    let mut whole = vec![[0.0f32; 2]; n];
    pikopiko::synth::player(song.clone(), SR).render(&mut whole);
    let mut p = pikopiko::synth::player(song, SR);
    assert!(p.route_out(0, true));
    let mut main = vec![[0.0f32; 2]; n];
    let mut outs = vec![[0.0f32; 2]; n];
    p.render_outs(&mut main, &mut outs);
    assert!(energy(&outs, 0) > 1.0);
    for i in 0..n {
        for c in 0..2 {
            assert!(
                (main[i][c] + outs[i][c] - whole[i][c]).abs() < 1e-5,
                "frame {i}"
            );
        }
    }
}

/// マイコン向けのバイナリには、ミキサーの値とバスがあっても書き出せ、`Sequencer` は音源の中で混ぜた音を鳴らす。
#[test]
fn binary_ignores_the_mixer() {
    let src = "#synth ay\n#bus glue %comp=60\nA t120 %bus=glue %mix.fader=50 o4 l4 c e\nB o3 c2";
    let song = pikopiko::synth::compile(src).0.unwrap();
    // 変換は止めず、マイコンでは使われないことを知らせる（W0122）
    let w = pikopiko::export::binary::ignored_mixer(&song, pikopiko::synth::all()).unwrap();
    assert_eq!(w.code, "W0122");
    let plain_song = pikopiko::synth::compile("#synth ay\nA %pan=4 c").0.unwrap();
    assert!(pikopiko::export::binary::ignored_mixer(&plain_song, pikopiko::synth::all()).is_none());
    let bytes = pikopiko::export::binary::encode(&song).unwrap();
    // マイコンと同じく、包まない AY の音源で鳴らす（隠れたトラックの分のチャンネルも渡す）
    let mut seq = pikopiko_runtime::binary::Sequencer::<26>::new(&bytes, SR).unwrap();
    let mut ay =
        pikopiko::synth::AySynth::new(pikopiko::synth::AyConfig::ay(), SR, song.tracks.len());
    let n = 24_000;
    let mut via_binary = vec![[0.0f32; 2]; n];
    seq.render(&mut ay, &mut via_binary);
    // ミキサーの値とバスを書かない曲と同じ音
    let plain = pikopiko::synth::compile("#synth ay\nA t120 o4 l4 c e\nB o3 c2")
        .0
        .unwrap();
    let mut p = pikopiko::synth::player(Arc::new(plain), SR);
    let mut via_player = vec![[0.0f32; 2]; n];
    p.render(&mut via_player);
    assert_eq!(via_binary, via_player);
}

/// 範囲の外の `%mix.pan` は、一覧の名前 `mix.pan` で知らせ、案内もそのまま書ける形にする
/// （音源の `%pan` と取り違えない）。曲の中のバスの値も同じ。
#[test]
fn out_of_range_names_the_mixer_value() {
    for src in [
        "#synth ay\nA %mix.pan=30 c",
        "#synth ay\n#bus glue %mix.pan=30\nA %bus=glue c",
    ] {
        let (_, d) = pikopiko::synth::compile(src);
        let e = d.iter().find(|d| d.code == "E0301").expect("E0301");
        assert!(e.message().contains("`%mix.pan`"), "{}", e.message());
        assert_eq!(e.suggestion.as_deref(), Some("%mix.pan=16"));
        // 案内のとおりに直すと通る
        let fixed = src.replace("%mix.pan=30", "%mix.pan=16");
        assert!(pikopiko::synth::compile(&fixed).1.is_empty());
    }
}
