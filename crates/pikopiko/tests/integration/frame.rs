//! フレームの長さ（`#frame 50`）。

use std::sync::Arc;

use pikopiko::export::binary::encode;
use pikopiko::synth::create_builtin;
use pikopiko::{compile, EventKind, Player};
use pikopiko_runtime::binary::{Sequencer, FLAG_FRAME_50};

const SR: u32 = 12_000;

fn codes(src: &str) -> Vec<&'static str> {
    match compile(src) {
        Ok(_) => Vec::new(),
        Err(d) => d.iter().map(|d| d.code).collect(),
    }
}

fn render(src: &str, frames: usize) -> Vec<[f32; 2]> {
    let mut p = Player::new(Arc::new(compile(src).unwrap()), SR);
    let mut out = vec![[0.0f32; 2]; frames];
    p.render(&mut out);
    out
}

/// 最後に音が出ていたサンプルの位置。
fn last_sound(buf: &[[f32; 2]]) -> usize {
    buf.iter()
        .rposition(|f| f[0] != 0.0 || f[1] != 0.0)
        .unwrap()
}

#[test]
fn directive_and_errors() {
    assert_eq!(compile("A c").unwrap().frame_hz, 60);
    assert_eq!(compile("#frame 60\nA c").unwrap().frame_hz, 60);
    assert_eq!(compile("#frame 50\nA c").unwrap().frame_hz, 50);
    assert_eq!(codes("#frame 55\nA c"), ["E0228"]);
    assert_eq!(codes("#frame\nA c"), ["E0228"]);
    assert_eq!(codes("#frame 50 60\nA c"), ["E0228"]);
    assert_eq!(codes("#frame 50\n#frame 60\nA c"), ["E0218"]);
    assert_eq!(codes("A c\n#frame 50"), ["E0217"]);
}

#[test]
fn frame_60_is_the_same_as_writing_nothing() {
    let src = "@env p = 15 12 9 6 3 0\n@vib w = 6 55 40\n@detune d = 0 -20 * 20\nA t140 @env p @vib w @detune d l8 c {d g}4 e";
    let a = render(src, SR as usize * 2);
    let b = render(&format!("#frame 60\n{src}"), SR as usize * 2);
    assert_eq!(a, b);
}

#[test]
fn envelopes_run_at_50_frames_per_second() {
    // 15 → 0 を 6 フレームで：60Hz なら 0.1 秒、50Hz なら 0.12 秒で無音になる
    let src = "@env p = 15:6 0\nA @env p q8 c1";
    let at60 = last_sound(&render(src, SR as usize));
    let at50 = last_sound(&render(&format!("#frame 50\n{src}"), SR as usize));
    let f60 = SR as usize * 6 / 60;
    let f50 = SR as usize * 6 / 50;
    assert!(at60.abs_diff(f60) <= 2, "{at60} / {f60}");
    assert!(at50.abs_diff(f50) <= 2, "{at50} / {f50}");
}

#[test]
fn portamento_frames_follow_the_frame_rate() {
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
    // 120 BPM の 4分音符 = 0.5 秒
    assert_eq!(frames("A t120 {c e}4"), 30);
    assert_eq!(frames("#frame 50\nA t120 {c e}4"), 25);
}

#[test]
fn binary_uses_the_frame_flag_and_matches_player() {
    let src = "#frame 50\n@env p = 15 12 9 6 3 0\n@vib w = 6 55 40\n@arp m = * 0 4 7\nA t150 @env p @vib w l8 c {d g}4 e\nB @arp m o3 c2 r2";
    let song = compile(src).unwrap();
    let bytes = encode(&song).unwrap();
    assert_eq!(bytes[0] >> 4, 1);
    assert_ne!(bytes[0] & FLAG_FRAME_50, 0);
    let mut seq = Sequencer::<4>::new(&bytes, SR).unwrap();
    assert_eq!(seq.header().frame_hz, 50);
    let mut synth = create_builtin(song.primary_synth(), SR, song.tracks.len());
    let mut a = vec![[0.0f32; 2]; SR as usize * 3];
    for chunk in a.chunks_mut(257) {
        seq.render(synth.as_mut(), chunk);
    }
    let b = render(src, SR as usize * 3);
    assert_eq!(a, b);

    // #frame 60（既定）は書いても書かなくても同じバイト列（形式 1）
    let plain = encode(&compile("A c d e").unwrap()).unwrap();
    let with60 = encode(&compile("#frame 60\nA c d e").unwrap()).unwrap();
    assert_eq!(plain, with60);
    assert_eq!(plain[0] >> 4, 1);
}

#[test]
fn frame_flag_changes_only_the_frame_rate_and_flags_without_data_are_refused() {
    // 1/50 秒のフラグは、立てれば 1 フレーム 1/50 秒になるだけ（表は増えない）
    let mut bytes = encode(&compile("A c").unwrap()).unwrap();
    assert_eq!(bytes[0] >> 4, 1);
    assert_eq!(
        Sequencer::<4>::new(&bytes, SR).unwrap().header().frame_hz,
        60
    );
    bytes[0] |= FLAG_FRAME_50;
    assert_eq!(
        Sequencer::<4>::new(&bytes, SR).unwrap().header().frame_hz,
        50
    );
    // マーカーと拍子の表、拡張ヘッダーは、フラグを立てただけでは読めない（表がない）
    for flag in [0b0100, 0b1000] {
        let mut bytes = encode(&compile("#frame 50\nA c").unwrap()).unwrap();
        bytes[0] |= flag;
        assert!(Sequencer::<4>::new(&bytes, SR).is_err(), "flags {flag:#b}");
    }
}
