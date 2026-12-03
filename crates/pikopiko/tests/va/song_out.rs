//! 曲の出口（`#out 名前 %値…`）。
//! つながなければ `#bus` と同じ音になること、つなぐと出口のトラックの音が全体の音から分かれて出口の音に入る
//! こと（全体の音と出口の音を足すと、つながないときの音に戻る）、誤りの診断を確かめる。
#![cfg(feature = "va")]

use std::sync::Arc;

use pikopiko::compiler::diagnostic::Diagnostic;

const SR: u32 = 48_000;
const FRAMES: usize = 24_000;

fn compile(src: &str) -> (Option<pikopiko::Song>, Vec<Diagnostic>) {
    pikopiko::synth::compile(src)
}

fn song(src: &str) -> Arc<pikopiko::Song> {
    let (song, diags) = compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    Arc::new(song.unwrap())
}

fn codes(src: &str) -> Vec<String> {
    compile(src)
        .1
        .into_iter()
        .map(|d| d.code.to_string())
        .collect()
}

/// 曲を `FRAMES` だけ鳴らして、全体の音と出口の音（フレームごとに出口の数ずつ）を返す。
fn render_outs(
    song: Arc<pikopiko::Song>,
    route: &[usize],
    limiter: bool,
) -> (Vec<[f32; 2]>, Vec<[f32; 2]>) {
    let n = song.outs.len();
    let mut p = pikopiko::synth::player(song, SR);
    p.set_master_limiter(limiter);
    for &o in route {
        assert!(p.route_out(o, true));
    }
    let mut main = vec![[0.0f32; 2]; FRAMES];
    let mut outs = vec![[0.0f32; 2]; FRAMES * n];
    p.render_outs(&mut main, &mut outs);
    (main, outs)
}

const DRUMS: &str = "#synth va\n#out drums %comp=60 %comp_mix=35\nA t120 @5 %bus=drums o2 l4 c c c c\nB t120 @6 %bus=drums l4 r c r c\nC t120 @3 o4 l2 v12 e g";

/// 出口は、つながなければ同じ値のバスと同じ音になる。
#[test]
fn unrouted_out_sounds_like_a_bus() {
    let out = pikopiko::synth::render(&song(DRUMS), SR, 0);
    let bus = pikopiko::synth::render(&song(&DRUMS.replace("#out", "#bus")), SR, 0);
    assert_eq!(out, bus);
}

/// 出口は隠れたトラック（`#名前`）で、`Song::outs` に名前とトラックの番号が入る。
#[test]
fn outs_are_listed_in_the_song() {
    let s = song(DRUMS);
    assert_eq!(s.tracks, ["A", "B", "C", "#drums"]);
    assert_eq!(s.outs.len(), 1);
    assert_eq!(s.outs[0].name, "drums");
    assert_eq!(s.outs[0].track, 3);
    assert_eq!(s.out_index("drums"), Some(0));
    assert_eq!(s.out_index("voice"), None);
}

/// つなぐと出口の音が全体から分かれ、全体と出口を足すと、つながないときの音に戻る（リミッターを外したとき）。
#[test]
fn routed_out_splits_from_the_main_mix() {
    let (whole, none) = render_outs(song(DRUMS), &[], false);
    assert!(
        none.iter().all(|f| *f == [0.0, 0.0]),
        "unrouted outs are silent"
    );
    let (main, outs) = render_outs(song(DRUMS), &[0], false);
    let energy = |v: &[[f32; 2]]| v.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>();
    assert!(energy(&outs) > 1.0, "drums come out of the output");
    assert!(energy(&main) < energy(&whole), "drums leave the main mix");
    for i in 0..FRAMES {
        for c in 0..2 {
            let sum = main[i][c] + outs[i][c];
            assert!(
                (sum - whole[i][c]).abs() < 1e-4,
                "frame {i}: {sum} vs {}",
                whole[i][c]
            );
        }
    }
}

/// つないだ出口を戻すと、出口の音は 0 になり、全体へ戻る。
#[test]
fn out_can_be_unrouted() {
    let mut p = pikopiko::synth::player(song(DRUMS), SR);
    assert!(p.route_out(0, true));
    assert!(p.is_out_routed(0));
    assert!(p.route_out(0, false));
    assert!(!p.is_out_routed(0));
    assert!(!p.route_out(1, true), "no such output");
    let mut main = vec![[0.0f32; 2]; 4800];
    let mut outs = vec![[1.0f32; 2]; 4800];
    p.render_outs(&mut main, &mut outs);
    assert!(outs.iter().all(|f| *f == [0.0, 0.0]));
}

/// 複数の出口は、フレームごとに出口の数ずつ並ぶ。バスから出口へも送れる。
#[test]
fn several_outs_are_interleaved() {
    let src = "#synth va\n#out drums\n#out lead\n#bus kit %comp=40 %bus=drums\nA t120 @5 %bus=kit o2 l4 c c c c\nB t120 @3 %bus=lead o4 l1 v12 e";
    let s = song(src);
    assert_eq!(
        s.outs.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(),
        ["drums", "lead"]
    );
    let (_, outs) = render_outs(s, &[1], false);
    let (drums, lead): (Vec<_>, Vec<_>) = outs.chunks(2).map(|f| (f[0], f[1])).unzip();
    assert!(
        drums.iter().all(|f| *f == [0.0, 0.0]),
        "drums are not routed"
    );
    assert!(lead.iter().any(|f| f[0].abs() > 0.01));
}

/// 出口の誤り：ほかのバスへ送る（E0424）、9 個以上（E0424）、名前がない（E0234）、バスと同じ名前（E0234）、
/// ミキサーを使わない音源（`buzzer`。W0120）、送られない出口（W0121）。
#[test]
fn out_diagnostics() {
    assert_eq!(
        codes("#synth va\n#bus glue\n#out drums %bus=glue\nA %bus=drums c"),
        ["E0424"]
    );
    let many: String = (0..9).map(|i| format!("#out o{i}\n")).collect();
    let sends: String = (0..9).map(|i| format!("%bus=o{i} c ")).collect();
    assert_eq!(codes(&format!("#synth va\n{many}A {sends}")), ["E0424"]);
    assert_eq!(codes("#synth va\n#out\nA c"), ["E0234"]);
    assert_eq!(
        codes("#synth va\n#bus drums\n#out drums\nA %bus=drums c"),
        ["E0234"]
    );
    assert_eq!(codes("#synth buzzer\n#out drums\nA c"), ["W0120"]);
    assert_eq!(codes("#synth va\n#out drums\nA c"), ["W0121"]);
}

/// 出口のある曲で `render_outs` はメモリを確保しない作りで、出口のない曲では `render` と同じ音になる。
#[test]
fn render_outs_without_outs_matches_render() {
    let src = "#synth va\nA t120 @3 o4 l4 v12 c e g";
    let mut a = pikopiko::synth::player(song(src), SR);
    let mut b = pikopiko::synth::player(song(src), SR);
    let mut x = vec![[0.0f32; 2]; 4800];
    let mut y = vec![[0.0f32; 2]; 4800];
    a.render(&mut x);
    b.render_outs(&mut y, &mut []);
    assert_eq!(x, y);
}

/// `%out=名前` は出口へ送る `%bus=名前` と同じ。送り先が出口でなければ E0424、ないなら E0422。
#[test]
fn out_param_sends_to_an_output() {
    let by_out = pikopiko::synth::render(&song(&DRUMS.replace("%bus=drums", "%out=drums")), SR, 0);
    let by_bus = pikopiko::synth::render(&song(DRUMS), SR, 0);
    assert_eq!(by_out, by_bus);
    // バスから出口へも `%out=` で送れる
    let src = "#synth va\n#out drums\n#bus kit %comp=40 %out=drums\nA t120 @5 %bus=kit o2 l4 c c";
    assert!(compile(src).1.is_empty(), "{:?}", compile(src).1);
    assert_eq!(codes("#synth va\n#bus glue\nA %out=glue c"), ["E0424"]);
    assert_eq!(codes("#synth va\n#out drums\nA %out=drun c"), ["E0422"]);
    assert_eq!(codes("#synth va\n#out drums\nA %out=3 c"), ["E0424"]);
    assert_eq!(
        codes("#synth va\n#out a\n#out b %out=a\nA %bus=b c"),
        ["E0424"]
    );
    assert_eq!(
        codes("#synth buzzer\n#out drums\nA %out=drums c"),
        ["W0120"]
    );
}
