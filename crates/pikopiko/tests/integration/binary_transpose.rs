//! 再生中の移調（`Command::SetTranspose`）と範囲再生（`Sequencer::set_range`）：
//! `Player` と `Sequencer` がサンプル単位で同じ音を出す。

use std::sync::Arc;

use pikopiko::export::binary::encode;
use pikopiko::synth::create_builtin;
use pikopiko::{compile, Command, Player};
use pikopiko_runtime::binary::Sequencer;

const SR: u32 = 22_050;
const CHUNK: usize = 1000;

/// 先頭から `before` フレーム鳴らして `apply` を実行し、`after` フレームさらに鳴らす。
struct Run {
    player: Vec<[f32; 2]>,
    binary: Vec<[f32; 2]>,
}

fn run(
    src: &str,
    before: usize,
    after: usize,
    looping: bool,
    on_player: &dyn Fn(&mut Player),
    on_seq: &dyn Fn(&mut Sequencer<'_, 26>),
) -> Run {
    let song = compile(src).unwrap();
    let arc = Arc::new(song.clone());
    let mut p = Player::new(arc, SR);
    let bytes = encode(&song).unwrap();
    let mut seq = Sequencer::<26>::new(&bytes, SR).unwrap();
    let mut synth = create_builtin(song.primary_synth(), SR, song.tracks.len());
    if looping {
        p.handle(Command::SetLooping(true));
        seq.set_looping(true);
    }
    let mut a = vec![[0.0f32; 2]; before + after];
    let mut b = a.clone();
    p.render(&mut a[..before]);
    for c in b[..before].chunks_mut(CHUNK) {
        seq.render(synth.as_mut(), c);
    }
    on_player(&mut p);
    on_seq(&mut seq);
    p.render(&mut a[before..]);
    for c in b[before..].chunks_mut(CHUNK) {
        seq.render(synth.as_mut(), c);
    }
    Run {
        player: a,
        binary: b,
    }
}

fn assert_same(r: &Run, what: &str) {
    if let Some(i) = (0..r.player.len()).find(|&i| r.player[i] != r.binary[i]) {
        panic!(
            "{what}: {i} フレーム目で食い違う: {:?} / {:?}",
            r.player[i], r.binary[i]
        );
    }
}

const SONG: &str = "#synth ay\nA t150 @0 v13 l8 o4 cdefgab>c cdefgab>c\nB @0 v10 l4 o3 c g c g c g c g\nC @1 %noise=6 v9 l16 [c r c c]8";

#[test]
fn transposed_playback_matches_the_binary() {
    for semis in [-12i8, -5, 3, 7, 24, -24] {
        let r = run(
            SONG,
            SR as usize / 2,
            SR as usize,
            false,
            &|p| p.handle(Command::SetTranspose(semis)),
            &|s| s.set_transpose(semis),
        );
        assert_same(&r, &format!("transpose {semis}"));
    }
}

#[test]
fn transpose_changes_the_pitched_tracks_only() {
    let plain = run(SONG, 100, 20_000, false, &|_| {}, &|_| {});
    let up = run(
        SONG,
        100,
        20_000,
        false,
        &|p| p.handle(Command::SetTranspose(7)),
        &|s| s.set_transpose(7),
    );
    assert_ne!(plain.player, up.player);
    assert_ne!(plain.binary, up.binary);
    // ノイズだけのトラック（C）は移調しない：C だけの曲は同じ音になる
    let noise = "#synth ay\nC @1 %noise=6 v9 l16 [c r c c]8";
    let a = run(noise, 100, 8_000, false, &|_| {}, &|_| {});
    let b = run(
        noise,
        100,
        8_000,
        false,
        &|p| p.handle(Command::SetTranspose(9)),
        &|s| s.set_transpose(9),
    );
    assert_eq!(a.player, b.player);
    assert_eq!(a.binary, b.binary);
}

#[test]
fn transpose_is_clamped_and_zero_restores() {
    let a = run(SONG, 100, 8_000, false, &|_| {}, &|_| {});
    let b = run(
        SONG,
        100,
        8_000,
        false,
        &|p| {
            p.handle(Command::SetTranspose(5));
            p.handle(Command::SetTranspose(0));
        },
        &|s| {
            s.set_transpose(5);
            s.set_transpose(0);
        },
    );
    assert_eq!(a.player, b.player);
    let c = run(
        SONG,
        100,
        4_000,
        false,
        &|p| p.handle(Command::SetTranspose(100)),
        &|s| s.set_transpose(100),
    );
    let d = run(
        SONG,
        100,
        4_000,
        false,
        &|p| p.handle(Command::SetTranspose(24)),
        &|s| s.set_transpose(24),
    );
    assert_eq!(c.player, d.player);
}

#[test]
fn notes_beyond_the_synth_range_fold_by_octaves() {
    use pikopiko_runtime::synth::ay::{AyConfig, AySynth};
    use pikopiko_runtime::{transposed_key, Synth};
    let ay = AySynth::new(AyConfig::ay(), SR, 3);
    let (lo, hi) = ay.key_range(0);
    assert!(lo > 0 && hi >= 100, "{lo}..{hi}");
    // 範囲の中なら素直にずらす
    assert_eq!(transposed_key(&ay, 0, 60, 7), 67);
    // 上へ出れば 1 オクターブ下へ、下へ出れば 1 オクターブ上へ
    assert_eq!(transposed_key(&ay, 0, hi, 5), hi + 5 - 12);
    assert_eq!(transposed_key(&ay, 0, lo, -5), lo - 5 + 12);
    // 0 なら何もしない
    assert_eq!(transposed_key(&ay, 0, lo, 0), lo);
}

#[test]
fn ranges_match_the_player() {
    let song = compile(SONG).unwrap();
    let total = song.length_ticks;
    let (start, end) = (total / 4, total / 2);
    // 範囲の頭へ移動して、終わりで止まる
    let r = run(
        SONG,
        500,
        SR as usize * 3,
        false,
        &|p| {
            p.handle(Command::SetRange {
                start,
                end: Some(end),
            })
        },
        &|s| s.set_range(start, Some(end)),
    );
    assert_same(&r, "range");
    // 範囲をループする（ループ点のない曲は範囲の頭へ戻る）
    let r = run(
        SONG,
        500,
        SR as usize * 4,
        true,
        &|p| {
            p.handle(Command::SetRange {
                start,
                end: Some(end),
            })
        },
        &|s| s.set_range(start, Some(end)),
    );
    assert_same(&r, "range loop");
}

#[test]
fn a_range_end_stops_playback() {
    let song = compile(SONG).unwrap();
    let bytes = encode(&song).unwrap();
    let mut seq = Sequencer::<26>::new(&bytes, SR).unwrap();
    let mut synth = create_builtin(song.primary_synth(), SR, song.tracks.len());
    let end = song.length_ticks / 8;
    seq.set_range(0, Some(end));
    let mut buf = vec![[0.0f32; 2]; SR as usize * 6];
    seq.render(synth.as_mut(), &mut buf);
    assert!(seq.is_finished());
    assert_eq!(seq.range(), (0, Some(end)));
}

#[test]
fn folding_is_announced_once_per_transpose() {
    use pikopiko::{Notice, NoticeMask};
    use pikopiko_runtime::notice::SeqNotice;
    // AY の高い方の端に近い音を上へ移調すると、音域の外に出て折り返す
    let src = "#synth ay\nA t300 @0 v13 o8 l8 c d e f g a b >c";
    let song = compile(src).unwrap();
    let mut p = Player::new(Arc::new(song.clone()), SR);
    let bytes = encode(&song).unwrap();
    let mut seq = Sequencer::<26>::new(&bytes, SR).unwrap();
    let mut synth = create_builtin(song.primary_synth(), SR, song.tracks.len());
    p.handle(Command::SetNotify(NoticeMask::ALL));
    seq.set_notify(NoticeMask::ALL);
    p.handle(Command::SetTranspose(24));
    seq.set_transpose(24);
    let mut a = vec![[0.0f32; 2]; SR as usize * 2];
    let mut b = a.clone();
    p.render(&mut a);
    for c in b.chunks_mut(CHUNK) {
        seq.render(synth.as_mut(), c);
    }
    assert_eq!(a, b);
    let mut pn = Vec::new();
    while let Some(n) = p.poll_notice() {
        if matches!(n, Notice::Transposed { .. }) {
            pn.push(n);
        }
    }
    let mut sn = Vec::new();
    while let Some(n) = seq.poll_notice() {
        if matches!(n, SeqNotice::Transposed { .. }) {
            sn.push(n);
        }
    }
    assert_eq!(pn, [Notice::Transposed { track: 0 }]);
    assert_eq!(sn, [SeqNotice::Transposed { track: 0 }]);
    // 既定では受け取らない
    assert!(!NoticeMask::DEFAULT.contains(NoticeMask::TRANSPOSE));
}

#[cfg(feature = "va")]
#[test]
fn va_drums_are_not_transposed() {
    // スネア（@8）は音の高さを持たないので、移調しても同じ音。ベース（@0）は変わる
    let render = |src: &str, semis: i8| {
        let (song, diags) = pikopiko::synth::compile(src);
        assert!(!diags.iter().any(|d| d.is_error()), "{diags:?}");
        let song = Arc::new(song.unwrap());
        let synth = pikopiko::synth::create(
            pikopiko::synth::ALL,
            song.primary_synth(),
            SR,
            song.tracks.len(),
        );
        let mut p = Player::with_synth(song, SR, synth);
        p.handle(Command::SetTranspose(semis));
        let mut out = vec![[0.0f32; 2]; SR as usize];
        p.render(&mut out);
        out
    };
    let drum = "#synth va\nA @8 t120 l8 o4 c c c c";
    assert_eq!(render(drum, 0), render(drum, 7));
    let lead = "#synth va\nA @0 t120 l8 o4 c c c c";
    assert_ne!(render(lead, 0), render(lead, 7));
}
