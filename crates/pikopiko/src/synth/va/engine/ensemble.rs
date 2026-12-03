//! アンサンブル `ens`：1 つの音符を、奏者の人数分のポリフォニックの音（[`PolyVoice`]）で鳴らす。
//!
//! なぜあるか：劇伴の金管・弦は同じ旋律を何人かで吹く・弾く。スーパーソウ（`@1`）は声ごとに音程が
//! ずれても、出だし・エンベロープ・フィルター・ビブラートが 1 つなので「1 台のシンセ」に聞こえる。
//! `humanize` は和音の 2 音目から先だけ、層は 3 人までで固定のずれ。ここでは奏者ごとに次を変える：
//!
//! - 出だしの時刻（`ens_time`、音ごとに奏者ごとの乱数。1 人目＝主席はそろえてリズムをぼかさない）
//! - 音程の癖（`ens_pitch`、奏者ごとに固定）と、音ごとの揺れ（`ens_jitter`）
//! - ビブラートの深さの違いと、奏者ごとのゆっくりした音程の揺れ（`ens_vib`）。トラックの LFO を
//!   人数分持たず、深さの倍率と小さな揺れ（位相を 1 つ持つだけ）で、全員が同じに揺れるのを崩す
//! - 明るさ（`ens_tone`、フィルターの開き）と左右の位置（`ens_spread`）
//!
//! 奏者ごとの固定の値（音程の癖・明るさ・揺れの速さ・位置の並び）は、トラックのシードと奏者の番号から
//! 決まる。音ごとの値は `humanize` と同じシード固定の乱数から引くので、同じ曲は毎回同じ音になる。
//! 音量は、和音と同じく重なった音の数の平方根で割る（`poly_norm`）ので、人数を変えてもほぼ同じ。
//!
//! 守っている約束：`ens` 1（既定）では何もしない（今の音のまま）。確保しない。三角関数は `m` だけ。

use super::*;

/// 奏者の数（`ens`、1 なら `None`）。
pub(super) fn players(pv: ParamView<'_>) -> Option<usize> {
    let n = pv.raw(param::ENS) as usize;
    (n > 1).then_some(n.min(MAX_PLAYERS))
}

/// 奏者の数の上限。
pub(super) const MAX_PLAYERS: usize = 8;

/// 出だしの時刻のずれの最大（ms）の単位。
const ENS_TIME_MS: f32 = 1.0;

/// 奏者 `p` の、`k` 番目の固定の値（-1〜1）。トラックのシードと奏者の番号から決まる。
pub(super) fn player_rand(seed: u32, p: usize, k: u32) -> f32 {
    let mut x = seed ^ (p as u32 + 1).wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// 奏者ごとの固定の値の番号。
mod key {
    pub const PITCH: u32 = 1;
    pub const TONE: u32 = 2;
    pub const VIB_DEPTH: u32 = 3;
    pub const DRIFT_RATE: u32 = 4;
    pub const PHASE: u32 = 5;
}

/// 奏者 `p` の発振器の最初の位相のずらし（0〜1 周）。
///
/// 奏者はみな同じ音色なので、位相の表をそのまま使うと、出だしで全員の波形が同じ形で重なり、
/// 人数ぶん大きくなってから音程のずれでうなりながら小さくなる（音量が揺れ、持続が痩せて聞こえる）。
/// 本物の合奏では弓を下ろす瞬間の波形はばらばらなので、奏者ごとに決まった量だけ位相を回して
/// 出だしから重なり方を散らす。主席（0）は回さず、`ens` を使わない音と同じ出だしを保つ。
/// シードと奏者の番号だけで決まるので、毎回同じ音になる。
pub(super) fn phase_offset(seed: u32, p: usize) -> f32 {
    if p == 0 {
        0.0
    } else {
        0.5 + 0.5 * player_rand(seed, p, key::PHASE)
    }
}

/// 奏者 `p` の左右の位置（-1〜1）。人数で等しく並べ、主席（0）を真ん中寄りに置く。
fn position(p: usize, n: usize) -> f32 {
    if n <= 1 {
        return 0.0;
    }
    // 0, +1, -1, +2, -2 … の順に外へ広げる
    let step = p.div_ceil(2) as f32;
    let side = if p % 2 == 1 { 1.0 } else { -1.0 };
    let half = (n / 2).max(1) as f32;
    (side * step / half).clamp(-1.0, 1.0)
}

/// 奏者ごとに音の中で変える値（`PolyVoice::ens` に持つ）。
#[derive(Debug, Clone, Copy)]
pub(super) struct Player {
    /// ビブラートの深さの倍率。
    pub(super) vib_scale: f32,
    /// ゆっくりした音程の揺れの位相（0〜1）と速さ（Hz）。
    pub(super) drift_phase: f32,
    pub(super) drift_hz: f32,
    /// フィルターの開きのずれ（LFO の `cutoff` と同じ目盛り）。
    pub(super) tone: f32,
    /// 左右の音量（ステレオの位置）。
    pub(super) gain: [f32; 2],
}

impl Player {
    pub(super) const SOLO: Player = Player {
        vib_scale: 1.0,
        drift_phase: 0.0,
        drift_hz: 0.0,
        tone: 0.0,
        gain: [1.0, 1.0],
    };

    /// 奏者 `p`（`n` 人のうち）の値を決める。
    pub(super) fn new(pv: ParamView<'_>, seed: u32, p: usize, n: usize) -> Player {
        let pct = |id: u16| pv.raw(id) as f32 / 100.0;
        let vib = pct(param::ENS_VIB);
        let tone = pct(param::ENS_TONE);
        let spread = pct(param::ENS_SPREAD);
        let pos = position(p, n) * spread;
        // 位置は音量のバランスで（真ん中は左右とも 1）
        let gain = [(1.0 - pos).min(1.0), (1.0 + pos).min(1.0)];
        Player {
            vib_scale: 1.0 + 0.5 * vib * player_rand(seed, p, key::VIB_DEPTH),
            drift_phase: 0.5 + 0.5 * player_rand(seed, p, key::DRIFT_RATE),
            drift_hz: 0.4 + 0.4 * (1.0 + player_rand(seed, p, key::DRIFT_RATE)) * vib.min(1.0),
            tone: tone * 0.15 * player_rand(seed, p, key::TONE),
            gain,
        }
    }

    /// 1 サンプル進めて、この奏者の音程の倍率（ビブラートの深さの違い＋ゆっくりした揺れ）を返す。
    /// `lfo_cents` はトラックの LFO の音程の揺れ（セント）、`vib` は `ens_vib`（0〜1）。
    #[inline]
    pub(super) fn pitch_k(&mut self, lfo_cents: f32, vib: f32, sr: f32) -> f32 {
        let mut cents = lfo_cents * self.vib_scale;
        if vib > 0.0 {
            cents += vib * 6.0 * m::sin(self.drift_phase * core::f32::consts::TAU);
            dsp::advance(&mut self.drift_phase, (self.drift_hz / sr).min(0.49));
        }
        m::exp2(cents / 1200.0)
    }
}

/// 奏者 `p` の、この音での出だしの遅れ（サンプル）と音程のずれ（セント）。主席（0）は遅らせない。
pub(super) fn onset(
    pv: ParamView<'_>,
    seed: u32,
    p: usize,
    rand_time: f32,
    rand_cents: f32,
    sr: f32,
) -> (u32, f32) {
    let time_ms = pv.raw(param::ENS_TIME) as f32 * ENS_TIME_MS;
    let delay = if p == 0 {
        0
    } else {
        ((rand_time * 0.5 + 0.5) * time_ms * 0.001 * sr) as u32
    };
    let cents = pv.raw(param::ENS_PITCH) as f32 * player_rand(seed, p, key::PITCH)
        + pv.raw(param::ENS_JITTER) as f32 * rand_cents;
    (delay, cents)
}

/// アンサンブル（`ens`）が読むパラメータ。
pub(super) struct Ensemble;

impl ReadsParams for Ensemble {
    const USES: &'static [usize] = &[
        id16(param::ENS),
        id16(param::ENS_TIME),
        id16(param::ENS_PITCH),
        id16(param::ENS_JITTER),
        id16(param::ENS_VIB),
        id16(param::ENS_TONE),
        id16(param::ENS_SPREAD),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_spread_from_the_center() {
        assert_eq!(position(0, 1), 0.0);
        let p: Vec<f32> = (0..4).map(|i| position(i, 4)).collect();
        assert!(p.iter().all(|x| (-1.0..=1.0).contains(x)));
        assert!(p[1] > 0.0 && p[2] < 0.0);
    }

    #[test]
    fn player_values_are_fixed_and_differ() {
        assert_eq!(player_rand(7, 1, 1), player_rand(7, 1, 1));
        assert_ne!(player_rand(7, 1, 1), player_rand(7, 2, 1));
        assert!((-1.0..=1.0).contains(&player_rand(123, 5, 3)));
    }
}
