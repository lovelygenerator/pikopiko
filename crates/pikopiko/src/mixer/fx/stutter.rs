//! スタッター（`%stut`）。鳴っている音の直近の一かたまりを録り、拍に合わせて繰り返す効果。
//!
//! ハードコア・ブレイクコア・ダブステップなどで、ドラムやボーカルを「ダダダダ」と細かく
//! 刻むのに使う。`%stut` は繰り返す長さを MML の音長の分母で指定する（`16` なら 16 分音符、
//! 全音符 = 4 拍。`12` の 3 連符や `24` も書ける）。0 で何もしない。`%stut_dot` は付点の書き方で、1 なら長さを 1.5 倍（付点：`%stut=8 %stut_dot=1` は付点 8 分音符）、2 なら 1.75 倍（複付点）にする。割合 `%stut_gate`
//! （1〜100）は、1 回の繰り返しのうち鳴らす長さの割合で、残りは休み（ゲートのかかった刻み）。
//!
//! 動き：`%stut` を 0 から上げた瞬間から、その長さの分だけ今の音をそのまま通しながら録り、
//! 録り終えたら同じ区間を繰り返す。`%stut=8,%960` のように音長をつけた書き方（時間変化）は
//! 数値を変えるだけなので、使うときは `%stut=16` と `%stut=0` を小節の頭などに書いて入り切りする。
//!
//! 守っている約束：
//! - `%stut=0`（既定）のとき `update` が偽を返し、音を 1 サンプルも変えない・計算しない。
//! - 長さは録り始めのテンポで決める（途中でテンポが変わっても繰り返しの長さは変えない。
//!   刻みの途中で拍からずれないよう、音長の分母を変えたときだけ録り直す）。
//! - 長さの上限は約 2 秒（それより長い指定は 2 秒に切る）。
//! - 繰り返しの継ぎ目と鳴らす区間の終わりには約 1 ms のフェードをかける（プチノイズ対策）。
//! - バッファはチェーンを作るときだけ確保する。計算は四則演算だけで、環境によらず同じ値になる。

use crate::mixer::fx::{Effect, Params};
use crate::mixer::param;

/// 繰り返す長さの上限（秒）。
const MAX_SECS: f32 = 2.0;
/// 継ぎ目のフェードの長さ（秒）。
const FADE_SECS: f32 = 0.001;

/// チェーンに入れるスタッター。
pub(crate) struct StutterFx {
    buf: [Vec<f32>; 2],
    /// 繰り返す長さ（サンプル）。録り始めに決める。
    len: usize,
    /// 録り・再生の位置（0..len）。
    pos: usize,
    /// 録っている最中か（偽なら録ったものを繰り返している）。
    recording: bool,
    /// 今の音長の分母（0 は使っていない）と付点の数。変わったら録り直す。
    denom: u32,
    dot: u32,
    /// 鳴らす長さ（サンプル、`len` 以下）。
    sound_len: usize,
    fade: usize,
}

impl StutterFx {
    /// 録るバッファの長さ（サンプル）。
    fn buf_len(sample_rate: u32) -> usize {
        (MAX_SECS * sample_rate.max(1) as f32) as usize + 1
    }

    /// 録るバッファをここで作る。
    #[cfg(test)]
    pub(crate) fn new(sample_rate: u32) -> Self {
        let mut s = Self::lazy();
        s.prepare_all(sample_rate);
        s
    }

    /// 録るバッファはまだ作らない。`%stut` を使うと分かったトラックだけ、鳴らす前に
    /// [`Effect::prepare`] で作る。作るまでは素通し。
    pub(crate) fn lazy() -> Self {
        StutterFx {
            buf: [Vec::new(), Vec::new()],
            len: 0,
            pos: 0,
            recording: true,
            denom: 0,
            dot: 0,
            sound_len: 0,
            fade: 1,
        }
    }

    /// 継ぎ目をなめらかにするゲイン（0〜1）。鳴らす区間の頭と終わりで 0 に寄る。
    fn gain(&self, n: usize) -> f32 {
        if n >= self.sound_len {
            return 0.0;
        }
        let edge = n.min(self.sound_len - 1 - n);
        if edge >= self.fade {
            1.0
        } else {
            (edge as f32 + 1.0) / (self.fade as f32 + 1.0)
        }
    }
}

impl Effect for StutterFx {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        let denom = p.get_hi(param::STUT) as u32;
        if denom == 0 || self.buf[0].is_empty() {
            self.denom = 0;
            self.recording = true;
            self.pos = 0;
            return false;
        }
        let dot = p.get_hi(param::STUT_DOT) as u32;
        if denom != self.denom || dot != self.dot {
            // 使い始め・音長（付点を含む）を変えたとき：長さを決めて録り直す
            self.denom = denom;
            self.dot = dot;
            let bpm = p.bpm.max(1.0);
            // 付点 1 つで 1.5 倍、2 つで 1.75 倍（`2 − 2^-dot`）
            let dotted = 2.0 - 1.0 / (1u32 << dot.min(2)) as f32;
            let secs = 240.0 / (bpm * denom as f32) * dotted;
            let max = self.buf[0].len() - 1;
            self.len = ((secs * sample_rate) as usize).clamp(1, max);
            self.pos = 0;
            self.recording = true;
        }
        let gate = p.get_hi(param::STUT_GATE).clamp(1.0, 100.0);
        self.sound_len = ((self.len as f32 * gate / 100.0) as usize).clamp(1, self.len);
        self.fade = ((FADE_SECS * sample_rate) as usize).clamp(1, self.sound_len / 2 + 1);
        true
    }

    fn process(&mut self, x: [f32; 2], _sample_rate: f32) -> [f32; 2] {
        if self.len == 0 {
            return x;
        }
        let out = if self.recording {
            self.buf[0][self.pos] = x[0];
            self.buf[1][self.pos] = x[1];
            x
        } else {
            let g = self.gain(self.pos);
            [self.buf[0][self.pos] * g, self.buf[1][self.pos] * g]
        };
        self.pos += 1;
        if self.pos >= self.len {
            self.pos = 0;
            self.recording = false;
        }
        out
    }

    fn prepare(&mut self, param: usize, value: u32, sample_rate: u32) {
        if param == crate::mixer::param::id16(param::STUT) && value > 0 {
            self.prepare_all(sample_rate);
        }
    }

    fn buffer_bytes(&self) -> usize {
        self.buf
            .iter()
            .map(|b| core::mem::size_of_val(b.as_slice()))
            .sum()
    }

    fn prepare_all(&mut self, sample_rate: u32) {
        if self.buf[0].is_empty() {
            let n = Self::buf_len(sample_rate);
            self.buf = [vec![0.0; n], vec![0.0; n]];
        }
    }

    fn clear(&mut self) {
        for b in &mut self.buf {
            b.fill(0.0);
        }
        self.len = 0;
        self.pos = 0;
        self.recording = true;
        self.denom = 0;
        self.dot = 0;
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for StutterFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id16(param::STUT),
        crate::mixer::param::id16(param::STUT_GATE),
        crate::mixer::param::id16(param::STUT_DOT),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(stut: u32, gate: u32) -> Vec<u32> {
        let mut v = vec![0u32; crate::mixer::param::ID_SPACE];
        v[usize::from(param::STUT)] = stut;
        v[usize::from(param::STUT_GATE)] = gate;
        v
    }

    /// 1 秒 = 1000 サンプル、120 BPM、4 分音符（`stut=4`）= 500 サンプル。
    fn run(stut: u32, gate: u32, n: usize) -> Vec<f32> {
        let v = values(stut, gate);
        let p = Params::new(&v).with_grain_ctx(120.0, 0.0);
        let mut fx = StutterFx::new(1000);
        assert!(fx.update(&p, 1000.0));
        (0..n)
            .map(|i| fx.process([i as f32 + 1.0, 0.0], 1000.0)[0])
            .collect()
    }

    #[test]
    fn off_does_nothing() {
        let v = values(0, 100);
        let p = Params::new(&v);
        let mut fx = StutterFx::new(1000);
        assert!(!fx.update(&p, 1000.0));
    }

    #[test]
    fn records_then_repeats_the_same_span() {
        let out = run(4, 100, 1500);
        // 録っている間は入力がそのまま出る
        assert_eq!(out[10], 11.0);
        assert_eq!(out[499], 500.0);
        // 録り終えたら、同じ区間を繰り返す（継ぎ目のフェード 1 サンプル分は除いて見る）
        assert_eq!(out[500 + 250], 251.0);
        assert_eq!(out[1000 + 250], 251.0);
    }

    #[test]
    fn gate_leaves_a_rest() {
        let out = run(4, 50, 1500);
        // 繰り返しの前半は鳴り、後半（250 サンプルから）は休み
        assert!(out[500 + 100] != 0.0);
        assert_eq!(out[500 + 300], 0.0);
        assert_eq!(out[500 + 499], 0.0);
    }

    #[test]
    fn length_follows_the_note_value() {
        // 8 分音符 = 250 サンプルで繰り返しに入る
        let out = run(8, 100, 600);
        assert_eq!(out[249], 250.0);
        assert_eq!(out[250 + 100], 101.0);
    }

    #[test]
    fn long_spans_are_capped() {
        // 全音符を 30 BPM で = 8 秒だが、2 秒（2000 サンプル）に切る
        let v = values(1, 100);
        let p = Params::new(&v).with_grain_ctx(30.0, 0.0);
        let mut fx = StutterFx::new(1000);
        fx.update(&p, 1000.0);
        assert_eq!(fx.len, 2000);
    }

    #[test]
    fn dots_lengthen_the_span() {
        let len = |dot: u32| {
            let mut v = values(8, 100);
            v[usize::from(param::STUT_DOT)] = dot;
            let p = Params::new(&v).with_grain_ctx(120.0, 0.0);
            let mut fx = StutterFx::new(1000);
            fx.update(&p, 1000.0);
            fx.len
        };
        // 8 分音符 = 250 サンプル。付点で 375、複付点で 437
        assert_eq!(len(0), 250);
        assert_eq!(len(1), 375);
        assert_eq!(len(2), 437);
    }
}
