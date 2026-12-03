//! ステレオイメージャー（`%img`・`%img_mono`）。左右の広がり（サイド成分）を広げる・狭める。
//!
//! ## 何のためにあるか
//!
//! スーパーソウやパッドを広げすぎるとモノにしたとき薄くなり、狭いと小さく聞こえる。ミッド（左右の和）と
//! サイド（左右の差）に分け、サイドだけを増減する。低音は広げると定位がぼやけるので、`img_mono` より下の
//! サイドは常に消せる（低音をモノにまとめる）。
//!
//! ## 形と単位
//!
//! - `img`：広がり（0〜200。100 は何もしない、0 でモノ、200 でサイドを 2 倍）。
//! - `img_mono`：このカットオフ（`cutoff` と同じ 0〜127 の目盛り）より下のサイドを消す（0 は使わない）。
//! - ミッド `M = (L + R) / 2`、サイド `S = (L − R) / 2`。`L = M + S'`、`R = M − S'`（`S'` は増減したサイド）。
//!   モノの音は `S = 0` なので変わらない。
//!
//! ## 守っている約束
//!
//! - `img` が 100 で `img_mono` が 0 のあいだは音を 1 サンプルも変えない。一度でも使ったら戻しても通す。
//! - メモリを確保しない。

use crate::mixer::dsp::Svf;
use crate::mixer::fx::{Effect, Params};
use crate::mixer::{dsp::cutoff_hz, param};

pub(crate) struct ImagerFx {
    side_hp: Svf,
    width: f32,
    mono: bool,
    on: bool,
}

impl ImagerFx {
    pub(crate) fn new() -> Self {
        ImagerFx {
            side_hp: Svf::default(),
            width: 1.0,
            mono: false,
            on: false,
        }
    }
}

impl Effect for ImagerFx {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        let img = p.get_hi(param::IMG);
        let mono = p.get_hi(param::IMG_MONO);
        if img == 100.0 && mono <= 0.0 && !self.on {
            return false;
        }
        self.on = true;
        self.width = img / 100.0;
        self.mono = mono > 0.0;
        if self.mono {
            self.side_hp
                .set(cutoff_hz(mono), core::f32::consts::SQRT_2, sample_rate);
        }
        true
    }

    fn process(&mut self, x: [f32; 2], _sample_rate: f32) -> [f32; 2] {
        let mid = (x[0] + x[1]) * 0.5;
        let mut side = (x[0] - x[1]) * 0.5;
        if self.mono {
            side = self.side_hp.process(side).hp;
        }
        let side = side * self.width;
        [mid + side, mid - side]
    }

    fn clear(&mut self) {
        self.side_hp.clear();
        self.on = false;
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for ImagerFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id16(param::IMG),
        crate::mixer::param::id16(param::IMG_MONO),
    ];
}
