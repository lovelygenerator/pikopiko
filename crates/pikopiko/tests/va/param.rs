//! `Synth::param`：パラメータの今の値を読む。効果音の割り込みが、効果音の書き換える前の値に戻すのに使う。
#![cfg(feature = "va")]

use pikopiko::synth::va::engine::param;
use pikopiko::synth::va::{VaSynth, VA};
use pikopiko::synth::{Scope, SynthConfig};
use pikopiko::Synth;
use pikopiko_runtime::{param_id, set_param_id};

#[test]
fn reads_track_and_synth_params() {
    let mut synth = VaSynth::new(&SynthConfig::default(), 22_050, 2);
    let info = |i: usize| &VA.params[i];
    // トラック単位のパラメータはチャンネルごと
    assert_eq!(info(param::PAN as usize).scope, Scope::Track);
    let def = info(param::PAN as usize).default;
    assert_eq!(synth.param(0, param::PAN), Some(def));
    synth.set_param(0, param::PAN, 0);
    assert_eq!(synth.param(0, param::PAN), Some(0));
    assert_eq!(synth.param(1, param::PAN), Some(def));
    // 音源全体のパラメータは、どのチャンネルから読んでも同じ値
    let synth_wide = (0..VA.params.len())
        .find(|&i| info(i).scope != Scope::Track)
        .expect("音源全体のパラメータがある");
    let v = info(synth_wide).default + 1;
    synth.set_param(0, synth_wide as u8, v);
    assert_eq!(synth.param(1, synth_wide as u8), Some(v));
    // reset で初めの値に戻る
    synth.reset();
    assert_eq!(synth.param(0, param::PAN), Some(def));
    // 2 ページ目（256 以降）は `param_hi` で読み書きする。番号が 255 を超えても桁あふれで別の番号を読まない
    assert!(VA.params.len() > 256, "2 ページ目のパラメータがある");
    let hi = param::ADD_TILT_KEY;
    assert!(hi >= 256);
    let hi_def = info(usize::from(hi)).default;
    assert_eq!(param_id(&synth, 0, hi), Some(hi_def));
    set_param_id(&mut synth, 0, hi, 80);
    assert_eq!(param_id(&synth, 0, hi), Some(80));
    assert_eq!(param_id(&synth, 1, hi), Some(hi_def));
    // 1 ページ目の同じ下位の番号には影響しない
    assert_eq!(synth.param(0, hi as u8), param_id(&synth, 0, hi & 0xff));
    // ない番号・ないチャンネル（`as u8` にすると 256 を超える長さで別の番号に化ける）
    let len = VA.params.len() as u16;
    assert_eq!(param_id(&synth, 0, len), None);
    assert_eq!(synth.param(0, u8::MAX), param_id(&synth, 0, 255));
    assert_eq!(synth.param(5, param::PAN), None);
    assert_eq!(param_id(&synth, 5, hi), None);
}
