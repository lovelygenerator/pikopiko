//! シード固定のランダム生成（カテゴリ別）と、少し変える機能（mutate）。
//!
//! 現代系の音は層の組み合わせで性格が決まるので、ランダム生成はカテゴリのプリセットから始め、
//! 層の構成は保ったまま、音の高さ・長さ・フィルター・強さを幅の中で動かす。

use crate::synth::sfx_hd::params::{
    layer, layer_param, master, source, Category, HdParams, LAYERS, PARAMS,
};

/// シード固定の乱数（xorshift64*、splitmix64 でシードを混ぜる）。音源共通の部品。
pub use pikopiko_runtime::kit::Rng;

/// カテゴリ `cat` の効果音を、シード `seed` からランダムに作る。同じ引数なら同じ結果。
///
/// ```
/// use pikopiko::synth::sfx_hd::{generate, Category};
/// let a = generate(Category::Explosion, 3);
/// assert_eq!(a, generate(Category::Explosion, 3));
/// assert_ne!(a, generate(Category::Explosion, 4));
/// ```
pub fn generate(cat: Category, seed: u64) -> HdParams {
    let mut r = Rng::new(seed ^ ((cat as u64) << 56));
    let mut p = cat.preset();
    // 全体の高さを一緒に動かす（層どうしの音程の関係は保つ）
    let shift = r.range(-7, 7);
    // 長さは全体で 70〜140%
    let length = r.range(70, 140);
    for l in 0..LAYERS {
        let q = |x: usize| layer_param(l, x);
        let on = p.get(q(layer::SRC)) != source::OFF;
        // 引く回数を層によらず一定にする（シードと結果の対応がずれないように）
        let (a, b, c, d, e) = (
            r.range(-3, 3),
            r.range(-6, 6),
            r.range(70, 130),
            r.range(-10, 10),
            r.range(-15, 15),
        );
        if !on {
            continue;
        }
        for x in [layer::PITCH, layer::PEND] {
            let v = p.get(q(x)) as i32 + shift + if x == layer::PEND { a } else { 0 };
            p.set(q(x), v.max(0) as u32);
        }
        let dec = p.get(q(layer::DECAY)) as i32 * c / 100;
        p.set(q(layer::DECAY), dec.max(1) as u32);
        for x in [layer::CUT, layer::CEND] {
            let v = p.get(q(x)) as i32 + if x == layer::CUT { b } else { d };
            p.set(q(x), v.max(0) as u32);
        }
        let lv = p.get(q(layer::LEVEL)) as i32 + e;
        p.set(q(layer::LEVEL), lv.max(10) as u32);
    }
    p.set(master::LENGTH, length as u32);
    let drive = p.get(master::DRIVE) as i32 + r.range(-15, 15);
    p.set(master::DRIVE, drive.max(0) as u32);
    let rev = p.get(master::REV) as i32 + r.range(-10, 15);
    p.set(master::REV, rev.max(0) as u32);
    p
}

/// `p` を少し変えたものを返す。`amount` は 0〜100（%）で、各パラメータを幅の
/// `amount/10`％までずらす（100 で幅の ±10％）。層の音源・フィルターの種類・パン位置は変えない。
///
/// ```
/// use pikopiko::synth::sfx_hd::{mutate, Category};
/// let base = Category::Laser.preset();
/// assert_ne!(mutate(&base, 1, 50), base);
/// assert_eq!(mutate(&base, 1, 0), base);
/// ```
pub fn mutate(p: &HdParams, seed: u64, amount: u32) -> HdParams {
    let amount = amount.min(100) as i64;
    let mut r = Rng::new(seed);
    let mut out = *p;
    for (i, def) in PARAMS.iter().enumerate() {
        let hit = r.chance(50);
        let x = r.range(-1000, 1000) as i64;
        let fixed = i == master::PAN
            || (i < master::DRIVE
                && matches!(
                    i % crate::synth::sfx_hd::params::LAYER_PARAMS,
                    layer::SRC | layer::FTYPE
                ));
        if fixed || !hit {
            continue;
        }
        let span = (def.max - def.min) as i64;
        let delta = x * span * amount / 1_000_000;
        let delta = if delta == 0 && amount > 0 && x != 0 {
            x.signum()
        } else {
            delta
        };
        let v = (p.get(i) as i64 + delta).clamp(def.min as i64, def.max as i64);
        out.set(i, v as u32);
    }
    out
}
