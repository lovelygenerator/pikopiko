//! 層（`@layer2 名前`・`@layer3 名前`）を音源の側で鳴らす部品。
//!
//! ## 何のためにあるか
//!
//! 層は、翻訳が親のトラックの演奏を写して作る「隠れたトラック」で、ふつうの 1 トラックと同じに鳴る。
//! 音源の側ですることは次の 4 つ。
//!
//! 1. **親のエフェクトの前に足す**：層のトラック（`lay_of` が 0 でない）は、自分のエフェクト・センド・
//!    パン・サイドチェインを使わず、音（`voice` → 音量 `lay_level`・左右 `lay_pan`）を親の「層の入力」に
//!    足す。親は自分の音に層の入力を足してから、エフェクトのチェーン・パン・センドへ進む。層のトラックは
//!    親より後ろの番号なので、1 サンプルの中で層を先に回す（[`VaSynth::run_layers`]）。
//! 2. **鳴らす範囲と音程**：鍵盤の範囲（`lay_key_lo`・`lay_key_hi`）と強さの範囲（`lay_vel_lo`・`lay_vel_hi`）の
//!    外の音は鳴らさない。範囲の端は `lay_fade` で音量を下げる（クロスフェード）。音程は `lay_semi`
//!    （鍵盤をずらす）と `lay_cent`（音程のずれに足す）。
//! 3. **親にそろえる**：音ごとのばらつき（`humanize` の遅れと音程・変調の乱数）は、親がその音を鳴らす
//!    直前の乱数の状態を写して引く（[`LayerLink::snap`]）。同じ曲で親と層の `humanize` が同じなら、同じ
//!    ずれになり、アタックの層とボディの層がばらけない。ポリフォニックで空きがなく音を使い回すときは、
//!    親が止めた鍵盤の音を層でも止める（[`LayerLink::steal`]・[`LayerLink::follow`]）。
//! 4. **鳴り始めの遅れ**（`lay_delay`）：音の頭と離す所を同じだけ遅らせる（[`Pending`]）。
//!
//! ## 守っている約束
//!
//! - 層を使わない曲では、ここの処理はどれも動かない（`has_layers` が偽、`lay_of` が 0）。今までの音を
//!   1 サンプルも変えない（`tests/va/determinism.rs` のハッシュ）。
//! - `render()` の中で確保しない。状態は固定長（和音は最大 [`MAX_KEYS`] 音）。
//! - 同じ tick のイベントは親が先に来る（翻訳の約束）。親の乱数の状態は、親のその音のイベントの直前に覚える。

use super::*;

/// 遅らせて鳴らす和音の音の数の上限（翻訳の和音の上限と同じ）。
pub(super) const MAX_KEYS: usize = crate::compiler::song::MAX_CHORD_NOTES;

/// 1 回の音のイベントで、親が使い回して止めた鍵盤を覚える数。
const STEAL_KEYS: usize = 4;

/// 遅らせて鳴らす音（`lay_delay`）。
#[derive(Clone, Copy)]
pub(super) struct Pending {
    /// 鳴らすまでの残りのサンプル数。
    pub(super) left: u32,
    pub(super) keys: [u8; MAX_KEYS],
    pub(super) n: u8,
    pub(super) vel: u8,
    pub(super) legato: bool,
    /// 本体が和音として渡したか（[`VaSynth::play_keys`]）。
    pub(super) chord: bool,
}

/// 層と親のつながりの状態（`Channel` が 1 つ持つ）。親としての記録と、層としての状態の両方を置く。
#[derive(Clone, Copy)]
pub(super) struct LayerLink {
    /// 親として：最後の音のイベントの直前の乱数の状態（`humanize`・`mod_noise`）。層はこれを写して引く。
    pub(super) snap: (Noise, Noise),
    /// 親として：最後の音のイベントで、使い回して止めた音の鍵盤。
    pub(super) steal: [u8; STEAL_KEYS],
    pub(super) steal_n: u8,
    /// 層として：親が止めた鍵盤（この音のイベントの間だけ。同じ鍵盤の音を止める）。
    pub(super) follow: [u8; STEAL_KEYS],
    pub(super) follow_n: u8,
    /// 層として：範囲の端で下げる音量（音を鳴らすたびに決める。1 で下げない）。
    pub(super) gain: f32,
    /// 層として：本体から受け取った音程のずれ（`lay_cent` を足す前、1/256 セント）。
    pub(super) pitch_base: i32,
    /// 層として：遅らせて鳴らす音。
    pub(super) pending: Option<Pending>,
    /// 層として：遅らせて離すまでの残りのサンプル数（0 は予定なし）。
    pub(super) off_in: u32,
}

impl LayerLink {
    pub(super) fn new(humanize: Noise, mod_noise: Noise) -> Self {
        LayerLink {
            snap: (humanize, mod_noise),
            steal: [0; STEAL_KEYS],
            steal_n: 0,
            follow: [0; STEAL_KEYS],
            follow_n: 0,
            gain: 1.0,
            pitch_base: 0,
            pending: None,
            off_in: 0,
        }
    }

    /// 使い回して止めた鍵盤を覚える（親として）。
    pub(super) fn record_steal(&mut self, key: u8) {
        if (self.steal_n as usize) < STEAL_KEYS {
            self.steal[self.steal_n as usize] = key;
            self.steal_n += 1;
        }
    }

    /// 親が止めた鍵盤のうち、`active` の鍵盤があれば取り出す（層として）。
    pub(super) fn take_follow(&mut self, mut active: impl FnMut(u8) -> bool) -> Option<u8> {
        let n = self.follow_n as usize;
        let i = (0..n).find(|&i| active(self.follow[i]))?;
        let key = self.follow[i];
        self.follow[i] = self.follow[n - 1];
        self.follow_n -= 1;
        Some(key)
    }
}

/// 範囲 `[lo, hi]` の中の `x` の音量（端から `fade` 以内は直線で下げる）。範囲の外は 0。
fn range_gain(x: f32, lo: f32, hi: f32, fade: f32) -> f32 {
    if x < lo || x > hi {
        return 0.0;
    }
    if fade <= 0.0 {
        return 1.0;
    }
    let edge = (x - lo).min(hi - x) + 1.0;
    (edge / fade).min(1.0)
}

/// `lay_cent` のずれ（1/256 セント）。
fn cent_offset(c: &Channel) -> i32 {
    (c.raw(param::LAY_CENT) as i32 - 50) * 256
}

impl VaSynth {
    /// 表情（`expr`）の音量の係数を 1 サンプル分なめらかに目標へ近づける。
    pub(super) fn expr_step(c: &mut Channel, smoothing: &Smoothing) {
        let target = channel::expr_gain_target(c.param(param::EXPR).min(100.0));
        if c.expr_gain != target {
            c.expr_gain += (target - c.expr_gain) * smoothing.expr;
            if (c.expr_gain - target).abs() < 1e-6 {
                c.expr_gain = target;
            }
        }
    }

    /// 音のイベントの前の、層のための下ごしらえ。親なら乱数の状態を覚え、層なら親の状態を写して、
    /// 鳴らす範囲・音程を当てた鍵盤を返す。何も鳴らさないなら `None`（範囲の外・遅らせる）。
    pub(super) fn layer_keys(
        &mut self,
        ch: usize,
        keys: &[u8],
        vel: u8,
        legato: bool,
        chord: bool,
    ) -> Option<([u8; MAX_KEYS], usize)> {
        let n_in = keys.len().min(MAX_KEYS);
        let mut out = [0u8; MAX_KEYS];
        out[..n_in].copy_from_slice(&keys[..n_in]);
        let lay_of = self.channels.get(ch)?.raw(param::LAY_OF) as usize;
        if lay_of == 0 || lay_of > ch {
            // 親（または層でない）トラック：この音の直前の乱数の状態を覚える
            let c = self.channels.get_mut(ch)?;
            c.link.snap = (c.humanize, c.mod_noise);
            c.link.steal_n = 0;
            return Some((out, n_in));
        }
        let (parent_snap, parent_steal, parent_steal_n) = {
            let p = &self.channels[lay_of - 1];
            (p.link.snap, p.link.steal, p.link.steal_n)
        };
        let c = self.channels.get_mut(ch)?;
        c.humanize = parent_snap.0;
        c.mod_noise = parent_snap.1;
        c.link.follow = parent_steal;
        c.link.follow_n = parent_steal_n;
        let p = |i: u16| c.raw(i) as f32;
        let fade_keys = p(param::LAY_FADE) / 100.0 * 24.0;
        let fade_vel = p(param::LAY_FADE) / 100.0 * 4.0;
        let vel_gain = range_gain(
            vel as f32,
            p(param::LAY_VEL_LO),
            p(param::LAY_VEL_HI),
            fade_vel,
        );
        let semi = c.raw(param::LAY_SEMI) as i32 - 48;
        let mut n = 0;
        let mut gain_sum = 0.0;
        for &k in &keys[..n_in] {
            let g = vel_gain
                * range_gain(
                    k as f32,
                    p(param::LAY_KEY_LO),
                    p(param::LAY_KEY_HI),
                    fade_keys,
                );
            if g > 0.0 {
                out[n] = (k as i32 + semi).clamp(0, 127) as u8;
                gain_sum += g;
                n += 1;
            }
        }
        if n == 0 {
            // 範囲の外の音：鳴っている音は親と同じ所で離す
            if c.gate || c.poly.active || c.link.pending.is_some() {
                c.link.pending = None;
                self.note_off_now(ch);
            }
            return None;
        }
        c.link.gain = gain_sum / n as f32;
        let delay = c.raw(param::LAY_DELAY);
        if delay > 0 {
            c.link.pending = Some(Pending {
                left: ((delay as f32 / 1000.0 * self.sample_rate) as u32).max(1),
                keys: out,
                n: n as u8,
                vel,
                legato,
                chord,
            });
            return None;
        }
        Some((out, n))
    }

    /// 層の `note_off`。遅らせて鳴らす層は、離すのも同じだけ遅らせる。
    pub(super) fn layer_note_off(&mut self, ch: usize) -> bool {
        let Some(c) = self.channels.get_mut(ch) else {
            return true;
        };
        if c.raw(param::LAY_OF) == 0 {
            return false;
        }
        let delay = c.raw(param::LAY_DELAY);
        if delay == 0 {
            return false;
        }
        c.link.off_in = ((delay as f32 / 1000.0 * self.sample_rate) as u32).max(1);
        true
    }

    /// 層の音程のずれ：本体から受け取った値に `lay_cent` を足す。
    pub(super) fn layer_pitch(c: &mut Channel, cents_q8: i32) -> i32 {
        c.link.pitch_base = cents_q8;
        if c.raw(param::LAY_OF) == 0 {
            cents_q8
        } else {
            cents_q8 + cent_offset(c)
        }
    }

    /// `lay_cent` を書いたとき：今の音程のずれを、本体から受け取った値 + ずれにする。
    pub(super) fn layer_cent_written(c: &mut Channel) {
        let target = c.link.pitch_base + cent_offset(c);
        c.snap_pitch(target);
        c.pitch_glide.target = target;
    }

    /// 遅らせた音と離す予定を 1 サンプル進め、時間が来たら鳴らす・離す。層のある曲だけ呼ぶ。
    fn advance_pending(&mut self) {
        for ch in 0..self.channels.len() {
            let c = &mut self.channels[ch];
            if let Some(p) = &mut c.link.pending {
                p.left -= 1;
                if p.left == 0 {
                    let p = *p;
                    c.link.pending = None;
                    self.play_keys(ch, &p.keys[..p.n as usize], p.vel, p.legato, p.chord);
                }
            }
            let c = &mut self.channels[ch];
            if c.link.off_in > 0 {
                c.link.off_in -= 1;
                if c.link.off_in == 0 && c.link.pending.is_none() {
                    self.note_off_now(ch);
                }
            }
        }
    }

    /// 層のトラックを鳴らし、親の層の入力（`layer_in`）に足す。層のある曲だけ、1 サンプルの頭に呼ぶ。
    /// 層の音量（`lay_level` と範囲の端の音量）と左右（`lay_pan`）はここで掛ける。表情（`expr`）は
    /// 層のトラックにも写してあるので、層ごとに掛ける。
    pub(super) fn run_layers(&mut self, smoothing: &Smoothing) {
        self.advance_pending();
        let sr = self.sample_rate;
        let bpm = self.bpm;
        self.layer_in.iter_mut().for_each(|x| *x = [0.0; 2]);
        let n = self.channels.len();
        for i in 0..n {
            let lay_of = self.channels[i].raw(param::LAY_OF) as usize;
            if lay_of == 0 || lay_of > i {
                continue;
            }
            let c = &mut self.channels[i];
            c.advance_pitch();
            let [mut l, mut r] = Self::voice(c, sr, bpm, smoothing);
            Self::expr_step(c, smoothing);
            let g = c.raw(param::LAY_LEVEL) as f32 / 100.0 * c.link.gain * c.expr_gain;
            let pan = c.raw(param::LAY_PAN) as f32;
            if pan != 50.0 {
                l *= ((100.0 - pan) / 50.0).min(1.0);
                r *= (pan / 50.0).min(1.0);
            }
            let dst = &mut self.layer_in[lay_of - 1];
            dst[0] += l * g;
            dst[1] += r * g;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_gain_fades_at_the_edges() {
        assert_eq!(range_gain(10.0, 20.0, 40.0, 0.0), 0.0);
        assert_eq!(range_gain(30.0, 20.0, 40.0, 0.0), 1.0);
        // 端の鍵盤は 1/fade、内側へ 1 つずつ上がる
        assert!((range_gain(20.0, 20.0, 40.0, 4.0) - 0.25).abs() < 1e-6);
        assert!((range_gain(23.0, 20.0, 40.0, 4.0) - 1.0).abs() < 1e-6);
    }
}
