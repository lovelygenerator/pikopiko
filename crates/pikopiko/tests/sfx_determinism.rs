//! 機種をまたいで同じ音（同じサンプル列）になることを確かめる。
//!
//! 合成エンジンは整数だけで計算するので、CPU や OS が違っても結果はビット単位で同じになるはず。
//! ここでは書き出したサンプル列のハッシュを固定値と比べる。音を意図して変えたときは、
//! 値を更新する。
#![cfg(feature = "sfx")]

use pikopiko::synth::sfx::{generate, mutate, render_vec, Category};

/// FNV-1a（64 ビット）。
fn hash_i16(pcm: &[i16]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for s in pcm {
        for b in s.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

#[test]
fn engine_samples_are_fixed() {
    let mut all = Vec::new();
    for c in Category::ALL {
        all.extend(render_vec(&c.preset(), 44_100));
        all.extend(render_vec(&mutate(&generate(c, 11), 11, 40), 22_050));
    }
    assert_eq!(hash_i16(&all), EXPECTED, "len {}", all.len());
}

const EXPECTED: u64 = 18194907412497200113;

/// パラメータの生成も固定（乱数の並びが変わると、保存したシードの音が変わる）。
#[test]
fn generated_params_are_fixed() {
    let text: Vec<String> = Category::ALL
        .iter()
        .map(|&c| generate(c, 2026).to_text())
        .collect();
    assert_eq!(text, GENERATED);
}

const GENERATED: [&str; 8] = [
    "@0 %freq=96 %arp=60 %sustain=1 %punch=37 %decay=10",
    "@7 %wave=2 %freq=92 %slide=54 %min_freq=77 %sustain=13 %decay=5 %duty=35 %duty_sweep=138 %flange=7 %flange_sweep=90",
    "@2 %freq=78 %slide=67 %sustain=30 %punch=59 %decay=55 %lpf=73 %lpf_sweep=85 %lpf_res=0 %flange=28 %flange_sweep=88",
    "@7 %freq=73 %slide=133 %sustain=4 %decay=39 %duty=25",
    "@7 %wave=1 %slide=30 %sustain=10 %decay=16",
    "@7 %freq=61 %slide=138 %sustain=33 %decay=28 %duty=41 %hpf=22",
    "@6 %wave=1 %freq=71 %sustain=7 %vol=50",
    "@7 %wave=4 %freq=69 %sustain=17 %decay=18",
];
