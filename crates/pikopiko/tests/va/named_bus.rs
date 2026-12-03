//! 曲の中のバス（`#bus 名前 %値…`・`%bus=名前`）、トラックのミキサーの値（`%mix.名前`）、
//! プリフェーダーの送り（`send_pre`）。
//! 名前のバスが、休符だけのトラックへ番号で送ったときと同じ音になること、送る向きに並ぶこと、
//! 誤りの診断を確かめる。
#![cfg(feature = "va")]

use pikopiko::compiler::diagnostic::Diagnostic;

const SR: u32 = 48_000;

fn compile(src: &str) -> (Option<pikopiko::Song>, Vec<Diagnostic>) {
    pikopiko::synth::compile(src)
}

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn codes(src: &str) -> Vec<String> {
    compile(src)
        .1
        .into_iter()
        .map(|d| d.code.to_string())
        .collect()
}

fn rms(pcm: &[[f32; 2]]) -> f32 {
    (pcm.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>() / (2 * pcm.len()) as f32).sqrt()
}

/// 名前のバスは、休符だけのトラックを足して番号で送ったのと同じ音になる。
#[test]
fn named_bus_sounds_like_a_numbered_bus() {
    let named = render(
        "#synth va\n#bus drums %trim=50 %comp=60 %comp_mix=35\nA t120 @5 %bus=drums o2 l4 c c c c\nB t120 @6 %bus=drums l4 r c r c",
    );
    let numbered = render(
        "#synth va\nA t120 @5 %bus=3 o2 l4 c c c c\nB t120 @6 %bus=3 l4 r c r c\nC %trim=50 %comp=60 %comp_mix=35 r1",
    );
    assert_eq!(named, numbered);
}

/// バスは隠れたトラック（`#名前`）として曲の終わりに足し、送り先が後ろになるよう並べる。
#[test]
fn buses_are_hidden_tracks_in_sending_order() {
    let (song, diags) = compile(
        "#synth va\n#bus glue %fader=90\n#bus drums %comp=60 %bus=glue\nA @5 %bus=drums c\nB @1 %bus=glue c",
    );
    assert!(diags.is_empty(), "{diags:?}");
    let song = song.unwrap();
    assert_eq!(song.tracks, ["A", "B", "#drums", "#glue"]);
}

/// バスからバスへ送った音は、次のバスのエフェクトも通る（`fader` 0 のバスへ送ると消える）。
#[test]
fn bus_sends_to_the_next_bus() {
    let open = render("#synth va\n#bus a %bus=b\n#bus b\nA t120 @3 %bus=a o4 l1 v15 a");
    let closed = render("#synth va\n#bus a %bus=b\n#bus b %fader=0\nA t120 @3 %bus=a o4 l1 v15 a");
    assert!(rms(&open) > 0.01);
    assert!(rms(&closed) < 1e-6, "{}", rms(&closed));
}

#[test]
fn bus_diagnostics() {
    // 定義していないバス・循環・使っていないバス・ミキサーにない値・名前を書けない値
    assert_eq!(codes("#synth va\nA %bus=drums c"), ["E0422"]);
    assert!(codes("#synth va\n#bus a %bus=b\n#bus b %bus=a\nA %bus=a c").contains(&"E0423".into()));
    assert_eq!(codes("#synth va\n#bus drums %comp=60\nA c"), ["W0121"]);
    assert_eq!(
        codes("#synth va\n#bus drums %cutoff=3\nA %bus=drums c"),
        ["E0504"]
    );
    assert_eq!(codes("#synth va\n#bus drums\nA %rev=drums c"), ["E0219"]);
    assert_eq!(
        codes("#synth va\n#bus drums\n#bus drums\nA %bus=drums c"),
        ["E0234"]
    );
    assert_eq!(
        codes("#synth va\n#bus drums %comp=999\nA %bus=drums c"),
        ["E0301"]
    );
}

/// トラックとバスの合計が音源の上限を超えると E0503（`sfx` は 8 本）。
#[cfg(feature = "sfx")]
#[test]
fn too_many_tracks_with_buses() {
    let tracks: String = (0..8)
        .map(|i| format!("{} %bus=b c\n", char::from(b'A' + i)))
        .collect();
    let src = format!("#synth sfx\n#bus b %fader=90\n{tracks}");
    assert!(codes(&src).contains(&"E0503".into()), "{:?}", codes(&src));
}

/// `%mix.名前` はトラックのミキサーの値。`va` ではミキサーの値と同じ名前なので、`%名前` と同じ音。
#[test]
fn mix_prefix_writes_the_mixer_value() {
    let a = render("#synth va\nA t120 @3 %mix.fader=50 %mix.pan=2 o4 l2 v15 a");
    let b = render("#synth va\nA t120 @3 %fader=50 %pan=2 o4 l2 v15 a");
    assert_eq!(a, b);
    assert_eq!(codes("#synth va\nA %mix.cutoff=3 c"), ["E0504"]);
}

/// `send_pre=1` では、`fader` を 0 にしてもリバーブへは送る（プリフェーダーの送り）。
#[test]
fn pre_fader_send_keeps_the_reverb() {
    let post = render("#synth va\nA t120 @3 %fader=0 %rev=80 o4 l4 v15 a");
    let pre = render("#synth va\nA t120 @3 %fader=0 %rev=80 %send_pre=1 o4 l4 v15 a");
    assert!(rms(&post) < 1e-6, "{}", rms(&post));
    assert!(rms(&pre) > 1e-3, "{}", rms(&pre));
}
