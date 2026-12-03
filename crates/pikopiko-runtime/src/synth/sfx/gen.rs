//! シード固定のランダム生成（カテゴリ別）と、少し変える機能（mutate）。
//!
//! sfxr のカテゴリ別の作り方を、このモジュールのパラメータの単位に置き換えたもの。
//! 同じカテゴリ・同じシードなら、どの機種でも同じパラメータになる。

use super::fixed::Rng;
use super::params::{id, wave, Category, SfxParams, CENTER, PARAMS};

/// `slide` の値：`st_per_sec`（半音/秒）に近い値（d³/1000 の逆）。
fn slide_for(st_per_sec: i32) -> u32 {
    let a = st_per_sec.unsigned_abs() * 1000;
    // 整数の立方根
    let mut d = 0u32;
    while (d + 1) * (d + 1) * (d + 1) <= a && d < 100 {
        d += 1;
    }
    if st_per_sec < 0 {
        CENTER as u32 - d
    } else {
        CENTER as u32 + d
    }
}

/// カテゴリ `cat` の効果音を、シード `seed` からランダムに作る。
///
/// ```
/// use pikopiko_runtime::synth::sfx::{generate, Category};
/// let a = generate(Category::Laser, 7);
/// assert_eq!(a, generate(Category::Laser, 7)); // 同じシードなら同じ
/// assert_ne!(a, generate(Category::Laser, 8));
/// ```
pub fn generate(cat: Category, seed: u64) -> SfxParams {
    let mut r = Rng::new(seed ^ ((cat as u64) << 56));
    // 素の音から始める
    let mut p = Category::Tone.preset();
    let set = |p: &mut SfxParams, i: usize, v: i32| p.set(i, v.max(0) as u32);
    match cat {
        Category::Coin => {
            set(&mut p, id::WAVE, if r.chance(70) { 0 } else { 1 });
            set(&mut p, id::FREQ, r.range(76, 96));
            set(&mut p, id::SUSTAIN, r.range(0, 10));
            set(&mut p, id::DECAY, r.range(10, 40));
            set(&mut p, id::PUNCH, r.range(30, 60));
            if r.chance(60) {
                let jump = [3, 4, 5, 7, 12][r.range(0, 4) as usize];
                set(&mut p, id::ARP, 48 + jump);
                set(&mut p, id::ARP_TIME, r.range(4, 12));
            }
        }
        Category::Laser => {
            let w = [wave::SQUARE, wave::SAW, wave::SINE][r.range(0, 2) as usize];
            set(&mut p, id::WAVE, w as i32);
            if r.chance(33) {
                set(&mut p, id::FREQ, r.range(70, 100));
                set(&mut p, id::SLIDE, slide_for(-r.range(200, 1000)) as i32);
                set(&mut p, id::MIN_FREQ, r.range(0, 30));
            } else {
                let f = r.range(85, 110);
                set(&mut p, id::FREQ, f);
                set(&mut p, id::SLIDE, slide_for(-r.range(25, 200)) as i32);
                set(&mut p, id::MIN_FREQ, (f - r.range(15, 50)).max(20));
            }
            if r.chance(50) {
                set(&mut p, id::DUTY, r.range(5, 50));
                set(&mut p, id::DUTY_SWEEP, r.range(100, 140));
            } else {
                set(&mut p, id::DUTY, r.range(25, 50));
                set(&mut p, id::DUTY_SWEEP, r.range(60, 100));
            }
            set(&mut p, id::SUSTAIN, r.range(10, 30));
            set(&mut p, id::DECAY, r.range(5, 40));
            if r.chance(50) {
                set(&mut p, id::PUNCH, r.range(0, 30));
            }
            if r.chance(33) {
                set(&mut p, id::FLANGE, r.range(5, 30));
                set(&mut p, id::FLANGE_SWEEP, r.range(60, 100));
            }
            if r.chance(50) {
                set(&mut p, id::HPF, r.range(0, 30));
            }
        }
        Category::Explosion => {
            set(&mut p, id::WAVE, wave::NOISE as i32);
            if r.chance(50) {
                set(&mut p, id::FREQ, r.range(35, 60));
                set(&mut p, id::SLIDE, slide_for(-r.range(0, 30)) as i32);
            } else {
                set(&mut p, id::FREQ, r.range(55, 80));
                set(&mut p, id::SLIDE, slide_for(-r.range(10, 60)) as i32);
            }
            if r.chance(20) {
                set(&mut p, id::SLIDE, CENTER as i32);
            }
            if r.chance(33) {
                set(&mut p, id::REPEAT, r.range(10, 40));
            }
            set(&mut p, id::SUSTAIN, r.range(10, 40));
            set(&mut p, id::DECAY, r.range(20, 70));
            set(&mut p, id::PUNCH, r.range(20, 80));
            if r.chance(50) {
                set(&mut p, id::FLANGE, r.range(10, 60));
                set(&mut p, id::FLANGE_SWEEP, r.range(70, 100));
            }
            if r.chance(33) {
                set(&mut p, id::VIB_DEPTH, r.range(5, 30));
                set(&mut p, id::VIB_SPEED, r.range(5, 40));
            }
            if r.chance(50) {
                set(&mut p, id::LPF, r.range(70, 95));
                set(&mut p, id::LPF_SWEEP, r.range(60, 100));
            }
            set(&mut p, id::VOL, 60);
        }
        Category::Powerup => {
            if r.chance(50) {
                set(&mut p, id::WAVE, wave::SAW as i32);
            } else {
                set(&mut p, id::DUTY, r.range(20, 50));
            }
            set(&mut p, id::FREQ, r.range(55, 80));
            if r.chance(50) {
                set(&mut p, id::SLIDE, slide_for(r.range(10, 40)) as i32);
                set(&mut p, id::REPEAT, r.range(6, 20));
            } else {
                set(&mut p, id::SLIDE, slide_for(r.range(5, 60)) as i32);
                if r.chance(50) {
                    set(&mut p, id::VIB_DEPTH, r.range(5, 20));
                    set(&mut p, id::VIB_SPEED, r.range(10, 40));
                }
            }
            set(&mut p, id::SUSTAIN, r.range(0, 40));
            set(&mut p, id::DECAY, r.range(10, 50));
        }
        Category::Hit => {
            let w = [wave::SQUARE, wave::SAW, wave::NOISE][r.range(0, 2) as usize];
            set(&mut p, id::WAVE, w as i32);
            if w == wave::SQUARE {
                set(&mut p, id::DUTY, r.range(10, 50));
            }
            set(&mut p, id::FREQ, r.range(50, 90));
            set(&mut p, id::SLIDE, slide_for(-r.range(100, 400)) as i32);
            set(&mut p, id::SUSTAIN, r.range(0, 10));
            set(&mut p, id::DECAY, r.range(10, 30));
            if r.chance(50) {
                set(&mut p, id::HPF, r.range(10, 40));
            }
        }
        Category::Jump => {
            set(&mut p, id::DUTY, r.range(20, 50));
            set(&mut p, id::FREQ, r.range(55, 75));
            set(&mut p, id::SLIDE, slide_for(r.range(30, 120)) as i32);
            set(&mut p, id::SUSTAIN, r.range(10, 40));
            set(&mut p, id::DECAY, r.range(10, 30));
            if r.chance(50) {
                set(&mut p, id::HPF, r.range(10, 30));
            }
            if r.chance(50) {
                set(&mut p, id::LPF, r.range(60, 95));
            }
        }
        Category::Select => {
            set(&mut p, id::WAVE, if r.chance(50) { 0 } else { 1 });
            if r.chance(50) {
                set(&mut p, id::DUTY, r.range(10, 50));
            }
            set(&mut p, id::FREQ, r.range(70, 96));
            set(&mut p, id::SUSTAIN, r.range(2, 10));
            set(&mut p, id::DECAY, r.range(2, 10));
            set(&mut p, id::HPF, 10);
        }
        Category::Tone => {
            let w = [wave::SQUARE, wave::SAW, wave::SINE, wave::TRIANGLE][r.range(0, 3) as usize];
            set(&mut p, id::WAVE, w as i32);
            set(&mut p, id::FREQ, r.range(48, 84));
            set(&mut p, id::SUSTAIN, r.range(5, 40));
            set(&mut p, id::DECAY, r.range(5, 40));
        }
    }
    p
}

/// `p` を少し変えたものを返す。`amount` は 0〜100（%）で、各パラメータを幅の
/// `amount/10`％までずらす（100 で幅の ±10％）。波形とパン位置は変えない。
/// 同じシード・同じ量なら同じ結果になる。
///
/// ```
/// use pikopiko_runtime::synth::sfx::{mutate, Category};
/// let base = Category::Coin.preset();
/// let m = mutate(&base, 1, 50);
/// assert_ne!(m, base);
/// assert_eq!(m, mutate(&base, 1, 50));
/// assert_eq!(mutate(&base, 1, 0), base);
/// ```
pub fn mutate(p: &SfxParams, seed: u64, amount: u32) -> SfxParams {
    let amount = amount.min(100) as i64;
    let mut r = Rng::new(seed);
    let mut out = *p;
    for (i, def) in PARAMS.iter().enumerate() {
        // どのパラメータでも同じ回数だけ乱数を引き、並びがずれないようにする
        let hit = r.chance(50);
        let x = r.range(-1000, 1000) as i64;
        if i == id::WAVE || i == id::PAN || i == id::ALIAS || !hit {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slide_for_inverts_the_cube() {
        assert_eq!(slide_for(0), 100);
        assert_eq!(slide_for(1000), 200);
        assert_eq!(slide_for(-125), 50);
        assert_eq!(slide_for(27), 130);
    }

    #[test]
    fn generated_params_are_in_range_for_many_seeds() {
        for c in Category::ALL {
            for seed in 0..200 {
                let p = generate(c, seed);
                for (i, def) in PARAMS.iter().enumerate() {
                    let v = p.get(i);
                    assert!(v >= def.min && v <= def.max);
                }
                assert!(p.length_samples(44_100) > 0);
            }
        }
    }
}
