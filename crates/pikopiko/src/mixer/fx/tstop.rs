//! テープストップ（`%tstop`）。音がだんだん遅く・低くなって止まる効果。
//!
//! 入力を環状バッファへ書き続け、出力はそこから読む。`%tstop`（0〜100）は読み出しが遅くなる度合いで、
//! 読み出しの遅れ（書き込みからどれだけ前を読むか）が 1 サンプルあたり `tstop/100` ずつ増える
//! （100 で読み出しが完全に止まる）。`%tstop=100,8` のように音長をつけた書き方（時間変化）で動かす。
//!
//! 守っている約束：
//! - 遅れが 0 のとき、出力は入力と 1 サンプルも違わない（`%tstop` を使っていない曲の音は変わらない）。
//! - `%tstop` を下げたら、遅れを 1 サンプルあたり 1 ずつ取り戻す（読み出しが 2 倍の速さで進む＝
//!   テープが走り出す）。遅れが 0 になったら素通しに戻る。
//! - 遅れが最大（約 2 秒）に達したら無音（止まったテープ）。その状態で `%tstop=0` に戻したら、
//!   バッファを空にしてすぐ素通しへ戻る（止まる前の古い音が出ないように）。
//! - バッファはチェーンを作るときだけ確保する。速さの計算は四則演算だけで、環境によらず同じ値になる。

use crate::mixer::dsp::DelayLine;
use crate::mixer::fx::{Effect, Params};
use crate::mixer::param;

/// 遅れの最大（秒）。
const MAX_SECS: f32 = 2.0;

/// チェーンに入れるテープストップ。
pub(crate) struct TstopFx {
    lines: [DelayLine; 2],
    /// 読み出しの遅れ（サンプル）。
    lag: f32,
    max_lag: f32,
    /// 遅れが増える速さ（サンプルあたり、0〜1）。
    rate: f32,
    active: bool,
    /// 遅延線を作ったか（作るまでは素通し）。
    ready: bool,
}

impl TstopFx {
    /// 遅延線の長さ（サンプル）。
    fn line_len(sample_rate: u32) -> usize {
        (MAX_SECS * sample_rate.max(1) as f32) as usize + 4
    }

    /// 遅延線はまだ作らない。`%tstop` を使うと分かったトラックだけ、鳴らす前に [`Effect::prepare`] で
    /// 作る。作るまでは素通し。
    pub(crate) fn lazy() -> Self {
        TstopFx {
            lines: [DelayLine::new(0), DelayLine::new(0)],
            lag: 0.0,
            max_lag: 0.0,
            rate: 0.0,
            active: false,
            ready: false,
        }
    }
}

impl Effect for TstopFx {
    fn update(&mut self, p: &Params<'_>, _sample_rate: f32) -> bool {
        if !self.ready {
            return false;
        }
        self.rate = p.get(param::TSTOP) / 100.0;
        if self.rate <= 0.0 && self.lag >= self.max_lag {
            // 止まりきったテープから戻すときは、古い音を出さずにすぐ素通しへ
            for l in &mut self.lines {
                l.clear();
            }
            self.lag = 0.0;
        }
        let want = self.rate > 0.0 || self.lag > 0.0;
        if want && !self.active {
            // 使い始め：書いていない間の古い中身が読まれないよう空から始める
            for l in &mut self.lines {
                l.clear();
            }
        }
        self.active = want;
        want
    }

    fn process(&mut self, x: [f32; 2], _sample_rate: f32) -> [f32; 2] {
        if self.rate > 0.0 {
            self.lag = (self.lag + self.rate).min(self.max_lag);
        } else if self.lag > 0.0 {
            self.lag = (self.lag - 1.0).max(0.0);
        }
        let mut out = [0.0; 2];
        for (side, line) in self.lines.iter_mut().enumerate() {
            line.push(x[side]);
            out[side] = if self.lag >= self.max_lag {
                0.0
            } else {
                line.tap_frac(self.lag)
            };
        }
        out
    }

    fn prepare(&mut self, param: usize, value: u32, sample_rate: u32) {
        if param == crate::mixer::param::id8(param::TSTOP) && value > 0 {
            self.prepare_all(sample_rate);
        }
    }

    fn buffer_bytes(&self) -> usize {
        if self.ready {
            self.lines
                .iter()
                .map(|l| l.len() * core::mem::size_of::<f32>())
                .sum()
        } else {
            0
        }
    }

    fn prepare_all(&mut self, sample_rate: u32) {
        if !self.ready {
            let len = Self::line_len(sample_rate);
            self.lines = [DelayLine::new(len), DelayLine::new(len)];
            self.max_lag = (len - 2) as f32;
            self.ready = true;
        }
    }

    fn clear(&mut self) {
        for l in &mut self.lines {
            l.clear();
        }
        self.lag = 0.0;
        self.active = false;
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for TstopFx {
    const USES: &'static [usize] = &[crate::mixer::param::id8(param::TSTOP)];
}
