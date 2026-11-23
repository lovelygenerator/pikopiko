//! オシロスコープの頭出し。

/// 波形を描き始める位置（上り向きのゼロ交差）。同じ周期の波形が毎回同じ位置から始まり、
/// 止まって見える。`window` サンプルを描けるよう、前半のなかで探し、なければ 0。
///
/// 波形そのもの（本体の出力の波形など）は加工せず、そのまま `samples[start..start + window]` を描けばよい。
pub fn trigger_start(samples: &[f32], window: usize) -> usize {
    let last = samples.len().saturating_sub(window);
    (1..=last)
        .find(|&i| samples[i - 1] < 0.0 && samples[i] >= 0.0)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_finds_the_first_rising_zero_crossing() {
        let s: Vec<f32> = (0..64).map(|i| ((i as f32) * 0.5).sin()).collect();
        let t = trigger_start(&s, 16);
        assert!(t > 0);
        assert!(s[t - 1] < 0.0 && s[t] >= 0.0);
        // 交差がなければ 0（無音・直流）
        assert_eq!(trigger_start(&[0.5; 64], 16), 0);
        // 短すぎるときも落ちない
        assert_eq!(trigger_start(&[0.1, -0.1], 16), 0);
    }
}
