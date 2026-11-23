//! 機種をまたいで同じ音（同じサンプル列）になることを確かめる。
//!
//! 三角関数・指数関数は `libm`（pure Rust）だけを使うので、CPU や OS が違っても結果は
//! ビット単位で同じになるはず。音を意図して変えたときは、値を更新する。
#![cfg(feature = "sfx-hd")]

use pikopiko::synth::sfx_hd::{generate, mutate, render, Category};

fn hash(pcm: &[[f32; 2]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for f in pcm {
        for s in f {
            for b in s.to_bits().to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
    }
    h
}

#[test]
fn engine_samples_are_fixed() {
    let mut all = Vec::new();
    for c in Category::ALL {
        all.extend(render(&c.preset(), 44_100));
        all.extend(render(&mutate(&generate(c, 11), 11, 40), 22_050));
    }
    assert_eq!(hash(&all), EXPECTED, "len {}", all.len());
}

const EXPECTED: u64 = 17638231216407589802;

/// パラメータの生成も固定（乱数の並びが変わると、保存したシードの音が変わる）。
#[test]
fn generated_params_are_fixed() {
    let text: Vec<String> = Category::ALL
        .iter()
        .map(|&c| generate(c, 2026).to_text())
        .collect();
    assert_eq!(
        text[0],
        "@0 %l1_level=92 %l1_pitch=106 %l1_pend=68 %l1_decay=264 %l1_cut=117 %l1_cend=86 %l2_pitch=118 %l2_pend=84 %l2_decay=140 %l3_level=27 %l3_pitch=66 %l3_pend=68 %l3_decay=32 %l3_cut=96 %l3_cend=110 %drive=11 %rev=29 %length=85"
    );
    assert_eq!(text[5], "@5 %l1_level=59 %l1_pitch=53 %l1_pend=56 %l1_decay=14 %l1_cut=114 %l1_cend=112 %l2_level=62 %l2_pitch=89 %l2_pend=89 %l2_decay=23 %rev=11 %length=89");
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.join("\n").bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    assert_eq!(h, GENERATED_HASH);
}

const GENERATED_HASH: u64 = 10388893822777127721;
