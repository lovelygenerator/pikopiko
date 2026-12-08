//! 音色を大まかに寄せるつまみ（[`Knob`]）。

use super::SynthSpec;

/// 大まかなつまみの段の最大（-`KNOB_STEPS`〜+`KNOB_STEPS`。0 は元の音のまま）。
pub const KNOB_STEPS: i32 = 5;

/// 音色を大まかに寄せるつまみ（「明るさ」「厚み」など）。
///
/// **何のためか**：音源のパラメータは数が多く（`va` は 80 以上）、名前と値の意味を知らないと
/// 音色を直せない。生成 AI が作った曲の音色を人が画面で直すとき、また AI が「明るさを 2 段上げる」
/// のように直すときに、同じ物差しで使える少数のつまみを音源の説明に持たせる。
///
/// **形**：つまみは 1 つ以上のパラメータを、段ごとに決まった量だけ動かす（[`Knob::targets`]）。
/// 段は相対で、`-KNOB_STEPS`〜`+KNOB_STEPS`。元の値（今の音色の値。なければパラメータの既定値）に
/// 「1 段の変化量 × 段」を足し、パラメータの範囲の端で止める（[`Knob::values`]）。相対にしたのは、
/// 0 に戻せば元の音に戻り、どの音色にも同じ向きで効くため（絶対値だと音色ごとに中心が違い、
/// 触った瞬間に音が跳ぶ）。
///
/// **約束**：つまみは MML のテキスト（`%名前=値`）を書き換えるための計算で、音源の音の計算には
/// 関わらない。`targets` の名前は音源の [`SynthSpec::params`] にあるもの（`tests/integration/synth.rs` が見張る）。
/// 説明の文は [`crate::synth::text_key::knob`] のキーで、音源の `locales/synths-*.ftl` に置く。
///
/// 項目は今後も増えるので `#[non_exhaustive]` にしてあり、このクレートの外では [`Knob::new`] で作る。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Knob {
    /// つまみの名前（英小文字。`bright` など）。画面の表示名は説明の文から引く。
    pub name: &'static str,
    /// 動かすパラメータの名前と、1 段あたりの変化量（負なら逆向き）。
    pub targets: &'static [(&'static str, i32)],
}

impl Knob {
    /// 名前と、動かすパラメータ（名前と 1 段あたりの変化量）から作る。
    pub const fn new(name: &'static str, targets: &'static [(&'static str, i32)]) -> Self {
        Self { name, targets }
    }

    /// `steps` 段にしたときの、動かすパラメータの新しい値（`targets` の順）。
    ///
    /// `base` は元の値の並び（名前と値）。そこにない名前は `spec` の既定値を元にする。
    /// `steps` は `-KNOB_STEPS`〜`KNOB_STEPS` に収め、結果はパラメータの範囲に収める。
    /// `spec` にない名前は飛ばす。
    pub fn values(
        &self,
        spec: &SynthSpec,
        steps: i32,
        base: &[(String, u32)],
    ) -> Vec<(&'static str, u32)> {
        let steps = steps.clamp(-KNOB_STEPS, KNOB_STEPS);
        self.targets
            .iter()
            .filter_map(|&(name, per_step)| {
                let info = spec.params.iter().find(|p| p.name == name)?;
                let start = base
                    .iter()
                    .rev()
                    .find(|(n, _)| n == name)
                    .map_or(info.default, |(_, v)| *v);
                let v = i64::from(start) + i64::from(per_step) * i64::from(steps);
                let v = v.clamp(i64::from(info.min), i64::from(info.max)) as u32;
                Some((name, v))
            })
            .collect()
    }
}
