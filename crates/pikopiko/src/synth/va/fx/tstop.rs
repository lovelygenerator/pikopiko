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

use crate::synth::va::dsp::DelayLine;
use crate::synth::va::engine::param;
use crate::synth::va::fx::{Effect, Params};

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
}

impl TstopFx {
    pub(crate) fn new(sample_rate: u32) -> Self {
        let len = (MAX_SECS * sample_rate.max(1) as f32) as usize + 4;
        TstopFx {
            lines: [DelayLine::new(len), DelayLine::new(len)],
            lag: 0.0,
            max_lag: (len - 2) as f32,
            rate: 0.0,
            active: false,
        }
    }
}

impl Effect for TstopFx {
    fn update(&mut self, p: &Params<'_>, _sample_rate: f32) -> bool {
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

    fn clear(&mut self) {
        for l in &mut self.lines {
            l.clear();
        }
        self.lag = 0.0;
        self.active = false;
    }
}
