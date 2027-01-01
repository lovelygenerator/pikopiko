//! 聞こえる大きさ（ラウドネス）を測る（[`max_momentary`]）。
//!
//! 音色の音量をそろえるときに波形の力（`loud_db`）で比べると、耳の鈍い低い音は小さく、耳の鋭い 2〜5kHz の多い音は
//! 大きく聞こえ、同じ種類の中でも最大 4dB ほどずれる。そこで放送や配信と同じ物差し（ITU-R BS.1770 の K 特性：
//! 高域の持ち上げと低域のカット）を掛けてから、400ms の窓でいちばん大きいところを取る（瞬間ラウドネスの最大）。
//!
//! `pikopiko-visualizer` の `Loudness` と同じ式。あちらは流れてくる音を測る部品で、本体はどのクレートにも
//! 音色の測定のためだけには依存しないので、要る分だけをここに持つ（値が合うことは基準の正弦波で確かめる）。

/// 2 次のフィルター（直接形 II 転置）1 段の係数。
struct Stage {
    b: [f64; 3],
    a: [f64; 2],
}

impl Stage {
    /// 段 1：約 1.7kHz から上を約 4dB 持ち上げる棚（頭で音が跳ね返る分）。
    fn shelf(sr: f64) -> Self {
        let q = 0.707_175_236_955_419_6;
        let k = (std::f64::consts::PI * 1_681.974_450_955_533 / sr).tan();
        let vh = 10f64.powf(3.999_843_853_973_347 / 20.0);
        let vb = vh.powf(0.499_666_774_154_541_6);
        let a0 = 1.0 + k / q + k * k;
        Stage {
            b: [
                (vh + vb * k / q + k * k) / a0,
                2.0 * (k * k - vh) / a0,
                (vh - vb * k / q + k * k) / a0,
            ],
            a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
        }
    }

    /// 段 2：約 38Hz から下を切るハイパス。
    fn high_pass(sr: f64) -> Self {
        let q = 0.500_327_037_323_877_3;
        let k = (std::f64::consts::PI * 38.135_470_876_024_44 / sr).tan();
        let a0 = 1.0 + k / q + k * k;
        Stage {
            b: [1.0, -2.0, 1.0],
            a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
        }
    }

    fn run(&self, z: &mut [f64; 2], x: f64) -> f64 {
        let y = self.b[0] * x + z[0];
        z[0] = self.b[1] * x - self.a[0] * y + z[1];
        z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// `frame` サンプルごとに区切った、`win` 区間の窓でいちばん大きいラウドネス（LUFS）。音がなければ -120。
/// 窓に満たない短い音は、足りない分を無音とみなす（短い音ほど小さく聞こえるため）。
pub(super) fn max_momentary(samples: &[[f32; 2]], sr: f64, frame: usize, win: usize) -> f64 {
    let stages = [Stage::shelf(sr), Stage::high_pass(sr)];
    let mut state = [[[0.0f64; 2]; 2]; 2];
    let env: Vec<f64> = samples
        .chunks(frame)
        .map(|chunk| {
            let mut sum = 0.0;
            for f in chunk {
                for (c, z) in state.iter_mut().enumerate() {
                    let y = stages[0].run(&mut z[0], f64::from(f[c]));
                    sum += stages[1].run(&mut z[1], y).powi(2);
                }
            }
            sum / frame as f64
        })
        .collect();
    let mut best = env.iter().take(win).sum::<f64>();
    let mut sum = best;
    for i in win..env.len() {
        sum += env[i] - env[i - win];
        best = best.max(sum);
    }
    let power = best / win.max(1) as f64;
    if power <= 1e-12 {
        return -120.0;
    }
    -0.691 + 10.0 * power.log10()
}
