//! 逆再生リバーブ（`#synth va rrev_lead=…`・`%rrev`・`%rrev_len`）。
//!
//! 見張るもの：(1) 先読みを入れても `%rrev` を使わなければ音の位置も中身も変わらない、
//! (2) 使うと音の頭の手前だけに膨らみが足され、頭に向かって大きくなる、(3) 先読みを入れない曲は
//! 何も変わらない（`%rrev` は何もしない。代わりに W0126 で知らせる）、(4) 決定的。
#![cfg(feature = "va")]

use super::util::SR;
use pikopiko::synth;

/// 音の頭の位置（t120 で 2 分音符 1 つ休んだあと = 1 秒）。
const ONSET: usize = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = synth::compile(src);
    assert!(!diags.iter().any(|d| d.is_error()), "{diags:?}");
    synth::render(&song.unwrap(), SR, 0)
}

fn rms(pcm: &[[f32; 2]]) -> f32 {
    (pcm.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>() / pcm.len().max(1) as f32).sqrt()
}

/// 1 秒休んでから 1 音鳴らす曲。`head` は音源の行、`param` はトラックの先頭に足すパラメータ。
fn song(head: &str, param: &str) -> String {
    format!("{head}\nA t120 @1 %attack=0 %release=30 {param} r2 o4 c8 r1")
}

#[test]
fn lead_without_rrev_keeps_every_sample() {
    let plain = render(&song("#synth va", ""));
    let lead = render(&song("#synth va rrev_lead=300", ""));
    let n = plain.len().min(lead.len());
    assert!(n > ONSET);
    assert_eq!(plain[..n], lead[..n]);
}

#[test]
fn rrev_without_lead_does_nothing() {
    let plain = render(&song("#synth va", ""));
    let ignored = render(&song("#synth va", "%rrev=100 %rrev_len=300"));
    assert_eq!(plain, ignored);
}

/// 先読みなしで `%rrev` を 0 より大きくすると W0126 を 1 つだけ出す。先読みがある・`%rrev=0` なら出さない。
#[test]
fn rrev_without_lead_warns_once() {
    let w0126 = |src: &str| {
        let (_, diags) = synth::compile(src);
        diags.iter().filter(|d| d.code == "W0126").count()
    };
    assert_eq!(w0126(&song("#synth va", "%rrev=100 %rrev=50")), 1);
    assert_eq!(w0126(&song("#synth va rrev_lead=300", "%rrev=100")), 0);
    assert_eq!(w0126(&song("#synth va", "%rrev=0")), 0);
    assert_eq!(w0126(&song("#synth va rrev_lead=0", "%rrev=100")), 1);
}

#[test]
fn swell_fills_the_gap_before_the_note_and_grows() {
    let on = render(&song("#synth va rrev_lead=300", "%rrev=100 %rrev_len=300"));
    let off = render(&song("#synth va rrev_lead=300", ""));
    let before = ONSET - 14_400..ONSET - 200;
    // 音の頭より前は、使わなければ無音
    assert_eq!(rms(&off[before.clone()]), 0.0);
    // 使うと膨らみが鳴り、頭に近いほど大きい
    let first = rms(&on[ONSET - 14_400..ONSET - 9_600]);
    let last = rms(&on[ONSET - 4_800..ONSET - 200]);
    assert!(first > 0.0, "start of the swell is silent");
    assert!(last > first * 3.0, "first {first} last {last}");
    // 膨らみの手前（長さの外）には出ない
    assert_eq!(rms(&on[..ONSET - 14_400 - 100]), 0.0);
    // 音の頭の位置と、頭より後ろの音は、膨らみの有無で変わらない（膨らみは頭の手前だけ）
    let after = ONSET + 2_400..ONSET + 9_600;
    let (a, b) = (rms(&on[after.clone()]), rms(&off[after]));
    assert!(a > 0.01 && (a - b).abs() < b * 0.2, "on {a} off {b}");
}

#[test]
fn swell_length_follows_rrev_len() {
    let short = render(&song("#synth va rrev_lead=300", "%rrev=100 %rrev_len=100"));
    // 100ms の膨らみは、音の頭の 150ms 前には届かない
    assert_eq!(rms(&short[ONSET - 14_400..ONSET - 7_200]), 0.0);
    assert!(rms(&short[ONSET - 3_000..ONSET - 200]) > 0.0);
}

#[test]
fn chord_makes_one_swell_and_results_are_deterministic() {
    let src = "#synth va rrev_lead=300\nA t120 @1 %attack=0 %release=30 %rrev=100 %rrev_len=200 r2 o4 'c e g'8 r1";
    let a = render(src);
    let b = render(src);
    assert_eq!(a, b);
    assert!(rms(&a[ONSET - 7_000..ONSET - 200]) > 0.0);
}
