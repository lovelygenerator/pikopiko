//! 和音の不協和度（緊張度）。
//!
//! 構成音の**音名の集合だけ**から、音の組み合わせのぶつかり具合を 0〜1 にする。調を知らなくてよいので、
//! 演奏中の和音（[`TrackSample::chord_pcs`](crate::TrackSample::chord_pcs)）にも、聴こえている音名の強さ
//! （[`Frame::chroma`](crate::Frame::chroma)）にも同じ関数が使える。短 2 度・長 7 度・三全音が多いほど高く、
//! 3 度・5 度の響きは低い。
//!
//! 調の中での役割（属和音の緊張、主和音の安定）は見えない：C のコードと G のコードは同じ値になる。
//! 解決（緊張が下がる瞬間）は [`Tension::resolved`] で分かる。

/// 音程クラス（半音の数を 6 以下に折りたたんだもの。1〜6）ごとの、ぶつかり具合の重み（0〜100）。
/// 添字は音程クラス（0 は使わない）。短 2 度・長 7 度が最も強く、三全音がそれに次ぐ。
const WEIGHT: [u32; 7] = [0, 100, 50, 15, 10, 5, 80];

/// 2 つの音名の間の重み（0〜100）。
fn pair_weight(a: usize, b: usize) -> u32 {
    let d = (a + 12 - b) % 12;
    WEIGHT[d.min(12 - d)]
}

/// 音名の集合（ビット n = 音名 n、0 = C）の不協和度（0〜1）。音が 1 つ以下なら 0。
///
/// 全部の 2 音の組み合わせの重みの平均。目安：長・短三和音 約 0.1、長 7・属 7 約 0.25〜0.3、減三和音 約 0.37、
/// 半音の塊（C・C♯・D）約 0.83。整数だけで計算する。
pub fn dissonance(pcs: u16) -> f32 {
    let notes: Vec<usize> = (0..12).filter(|&n| pcs >> n & 1 == 1).collect();
    if notes.len() < 2 {
        return 0.0;
    }
    let mut sum = 0u32;
    let mut pairs = 0u32;
    for (i, &a) in notes.iter().enumerate() {
        for &b in &notes[i + 1..] {
            sum += pair_weight(a, b);
            pairs += 1;
        }
    }
    sum as f32 / (pairs * 100) as f32
}

/// 音名ごとの強さ（0〜1。[`Frame::chroma`](crate::Frame::chroma) と同じ並び）の不協和度（0〜1）。
/// 組み合わせの重みを、2 音の強さの積で重みづけして平均する（強い音どうしのぶつかりが効く）。
/// 強さがほぼない（音が 1 つ以下と見なせる）ときは 0。範囲外・NaN は端に止める・0 にする。
pub fn dissonance_levels(chroma: &[f32; 12]) -> f32 {
    let level = |v: f32| {
        if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let mut sum = 0.0f32;
    let mut total = 0.0f32;
    for a in 0..12 {
        for b in a + 1..12 {
            let w = level(chroma[a]) * level(chroma[b]);
            sum += w * pair_weight(a, b) as f32 / 100.0;
            total += w;
        }
    }
    if total < 1e-4 {
        0.0
    } else {
        sum / total
    }
}

/// 上がるときの時定数（秒）。和音が変わったらすぐ濁りが見える。
const ATTACK_SECS: f32 = 0.08;
/// 下がるときの時定数（秒）。
const RELEASE_SECS: f32 = 0.4;
/// 解決と見なす、目標値の下がり幅。
const RESOLVE_DROP: f32 = 0.15;
/// 解決と見なす、下がる前の目標値の下限（もともと低いものが少し動いただけでは解決としない）。
const RESOLVE_FROM: f32 = 0.3;

/// なめらかにした緊張度と、解決の印。
#[derive(Debug, Clone, Default)]
pub struct Tension {
    value: f32,
    target: f32,
    resolved: bool,
}

impl Tension {
    pub fn new() -> Self {
        Self::default()
    }

    /// いまの緊張度（0〜1。なめらかにした値）。
    pub fn value(&self) -> f32 {
        self.value
    }

    /// 直前の更新で、緊張が大きく下がった（和音が濁りから澄んだ響きへ変わった）か。1 回の更新だけ真。
    pub fn resolved(&self) -> bool {
        self.resolved
    }

    /// 音名の集合（[`dissonance`]）で進める。`dt` は前回からの秒。
    pub fn update(&mut self, pcs: u16, dt: f32) -> f32 {
        self.step(dissonance(pcs), dt)
    }

    /// 音名ごとの強さ（[`dissonance_levels`]）で進める。
    pub fn update_levels(&mut self, chroma: &[f32; 12], dt: f32) -> f32 {
        self.step(dissonance_levels(chroma), dt)
    }

    /// 音が止まったとき、緊張なしとして下げる。
    pub fn relax(&mut self, dt: f32) {
        self.step(0.0, dt);
    }

    fn step(&mut self, target: f32, dt: f32) -> f32 {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.resolved = self.target >= RESOLVE_FROM && self.target - target >= RESOLVE_DROP;
        self.target = target;
        let tau = if target > self.value {
            ATTACK_SECS
        } else {
            RELEASE_SECS
        };
        self.value += (target - self.value) * (1.0 - (-dt / tau).exp());
        if self.value < 0.002 && target == 0.0 {
            self.value = 0.0;
        }
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 音名の並びからビット集合にする（C = 0）。
    fn set(pcs: &[u16]) -> u16 {
        pcs.iter().fold(0, |m, &p| m | 1 << p)
    }

    #[test]
    fn chords_order_by_how_much_they_clash() {
        let major = dissonance(set(&[0, 4, 7]));
        let minor = dissonance(set(&[0, 3, 7]));
        let maj7 = dissonance(set(&[0, 4, 7, 11]));
        let dom7 = dissonance(set(&[0, 4, 7, 10]));
        let dim = dissonance(set(&[0, 3, 6]));
        let cluster = dissonance(set(&[0, 1, 2]));
        assert!(major < 0.12 && minor < 0.15, "{major} {minor}");
        assert!(major < maj7 && maj7 < dom7 && dom7 < dim && dim < cluster);
        assert!((cluster - 250.0 / 300.0).abs() < 1e-6);
    }

    #[test]
    fn it_does_not_depend_on_the_root() {
        for root in 0..12u16 {
            let m = set(&[root % 12, (root + 4) % 12, (root + 7) % 12]);
            assert_eq!(dissonance(m), dissonance(set(&[0, 4, 7])), "{root}");
        }
    }

    #[test]
    fn one_note_and_silence_have_none() {
        assert_eq!(dissonance(0), 0.0);
        assert_eq!(dissonance(1 << 5), 0.0);
        assert_eq!(dissonance(set(&[0, 7])), 0.05, "完全 5 度");
        assert_eq!(dissonance(set(&[0, 1])), 1.0, "短 2 度");
        assert_eq!(dissonance(set(&[0, 6])), 0.8, "三全音");
    }

    #[test]
    fn levels_weight_strong_notes_and_ignore_bad_numbers() {
        let mut c = [0.0f32; 12];
        c[0] = 1.0;
        assert_eq!(dissonance_levels(&c), 0.0, "音が 1 つ");
        c[1] = 1.0;
        assert!((dissonance_levels(&c) - 1.0).abs() < 1e-6, "強い短 2 度");
        // 弱い音は、強い 2 音（5 度）の響きをほとんど変えない
        let mut d = [0.0f32; 12];
        d[0] = 1.0;
        d[7] = 1.0;
        d[1] = 0.02;
        assert!(dissonance_levels(&d) < 0.1);
        let mut bad = [0.0f32; 12];
        bad[0] = f32::NAN;
        bad[1] = f32::INFINITY;
        assert!(dissonance_levels(&bad).is_finite());
    }

    #[test]
    fn it_follows_a_chord_and_flags_the_resolution_once() {
        let mut t = Tension::new();
        let dim = set(&[0, 3, 6]);
        let major = set(&[0, 4, 7]);
        for _ in 0..60 {
            t.update(dim, 1.0 / 60.0);
        }
        assert!(t.value() > 0.3, "{}", t.value());
        assert!(!t.resolved());

        t.update(major, 1.0 / 60.0);
        assert!(t.resolved(), "減三和音から長三和音へ");
        t.update(major, 1.0 / 60.0);
        assert!(!t.resolved(), "印は 1 回だけ");
        for _ in 0..300 {
            t.update(major, 1.0 / 60.0);
        }
        assert!(t.value() < 0.15, "{}", t.value());
    }

    #[test]
    fn small_changes_and_silence_are_not_a_resolution() {
        let mut t = Tension::new();
        t.update(set(&[0, 4, 7]), 1.0 / 60.0);
        t.update(set(&[0, 3, 7]), 1.0 / 60.0);
        assert!(!t.resolved());
        for _ in 0..600 {
            t.relax(1.0 / 60.0);
        }
        assert_eq!(t.value(), 0.0);
        t.update(0, f32::NAN);
        assert!(t.value().is_finite());
    }
}
