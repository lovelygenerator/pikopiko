//! 単音・パラフォニック（`voice.rs` の `voice_raw`）とポリフォニック（`poly.rs` の `poly_raw`）、
//! 和音の音が同じ式で計算する部品。
//!
//! 2 つの経路は処理の順番が違う（単音は発振器を足してから共有のフィルターを通し、ポリフォニックは
//! 音ごとにフィルターを通してから足す）ので 1 つにはまとめない。同じ式が 2 か所に書き写されて
//! いて、片方だけ直すと音が食い違うものだけをここに置く。どれも元の式をそのまま移したもので、
//! 浮動小数点の計算の順番は変えない（`tests/va/determinism.rs` のハッシュが見張る）。

use super::*;

/// 音量のエンベロープ（立ち上がり・減衰・持続・余韻と、ブリッジミュートで縮める分）が読むパラメータ。
pub(super) struct AmpEnv;

impl ReadsParams for AmpEnv {
    const USES: &'static [usize] = &[
        id8(param::ATTACK),
        id8(param::DECAY),
        id8(param::SUSTAIN),
        id8(param::RELEASE),
        id16(param::TONE_LEN),
        id8(param::MUTE),
        id8(param::MUTE_VEL),
        id16(param::ACURVE),
        id16(param::DCURVE),
        id16(param::RCURVE),
    ];
}

/// 鳴らした音が消えるまでの長さ（`tone_len`）の倍率。どの作り方でも、減衰と余韻の時間に掛ける。
pub(super) fn tone_len(pv: ParamView<'_>) -> f32 {
    pv.raw(param::TONE_LEN) as f32 / 100.0
}

/// 音量エンベロープの減衰・余韻の速さの係数（`decay`・`release` の `id`）。ブリッジミュートの
/// 強さに応じて時間を縮める（物理モデルの弦 `string` では、ミュートは弦の減衰で作るので縮めない）。
/// `cache` は同じ `id` の前の値の覚え書き（引数が同じなら `exp` を計算し直さない。値は変わらない）。
pub(super) fn env_coef(
    pv: ParamView<'_>,
    id: u8,
    vel: u8,
    string: bool,
    sr: f32,
    cache: &mut CoefCache,
) -> f32 {
    let mute = if string { 0.0 } else { mute_amount(pv, vel) };
    cache.get(
        pv.raw(id) as f32 * 0.01 / 4.0 * (1.0 - MUTE_SHORTEN * mute) * tone_len(pv),
        sr,
    )
}

pub(super) use crate::mixer::dsp::CoefCache;

/// 2 つの引数から求める値の覚え書き。引数（ビット列）が前と同じなら、求め直さずに前の値を返す
/// （同じ引数から同じ式で求めた値なので、毎回求めるのと値は変わらない）。
#[derive(Clone, Copy)]
pub(super) struct Memo2 {
    key: Option<(u32, u32)>,
    value: f32,
}

impl Memo2 {
    pub(super) const NEW: Self = Memo2 {
        key: None,
        value: 0.0,
    };

    /// `f(a, b)`。引数が前と違うときだけ `f` を呼ぶ。`f` はいつも同じ式にする。
    #[inline(always)]
    pub(super) fn get(&mut self, a: f32, b: f32, f: impl FnOnce(f32, f32) -> f32) -> f32 {
        let key = (a.to_bits(), b.to_bits());
        if self.key != Some(key) {
            self.value = f(a, b);
            self.key = Some(key);
        }
        self.value
    }
}

/// 音量のエンベロープの減衰・余韻の係数（[`env_coef`]）の覚え書き。
#[derive(Clone, Copy)]
pub(super) struct AmpCoefs {
    pub(super) decay: CoefCache,
    pub(super) release: CoefCache,
}

impl AmpCoefs {
    pub(super) const NEW: Self = AmpCoefs {
        decay: CoefCache::NEW,
        release: CoefCache::NEW,
    };
}

/// トラックで毎サンプル使う係数の覚え書き。時間のパラメータはめったに変わらないので、変わったときだけ
/// `exp` を計算し直す。覚えた値は同じ引数から同じ式で求めたものなので、毎サンプル求めていたときと
/// 音は 1 ビットも変わらない。状態ではないので、鳴らし直しなどで消す必要はない。
#[derive(Clone, Copy)]
pub(super) struct CoefMemo {
    /// 音量のエンベロープ（単音・和音・ポリフォニックの音で共有。音ごとに違うのは段と値だけ）。
    pub(super) amp: AmpCoefs,
    /// 音程のエンベロープ（`pdecay`）と FM のエンベロープ（`fm_decay`）の減衰。
    pub(super) penv: CoefCache,
    pub(super) fm: CoefCache,
    /// フィルターのエンベロープと、汎用のエンベロープ 2 本。
    pub(super) fenv: EnvRatesCache,
    pub(super) menv: [EnvRatesCache; 2],
    /// ポリフォニックの大きさをそろえる係数を動かす速さ（[`POLY_NORM_SECS`]）と、そろえる先の値
    /// （重ねた数と `poly_norm` から求める）。
    pub(super) norm: CoefCache,
    pub(super) norm_target: Memo2,
    /// ドラムのチョーク（`CHOKE_SECS`）。
    pub(super) choke: CoefCache,
}

impl CoefMemo {
    pub(super) const NEW: Self = CoefMemo {
        amp: AmpCoefs::NEW,
        penv: CoefCache::NEW,
        fm: CoefCache::NEW,
        fenv: EnvRatesCache::NEW,
        menv: [EnvRatesCache::NEW; 2],
        norm: CoefCache::NEW,
        norm_target: Memo2::NEW,
        choke: CoefCache::NEW,
    };
}

/// 曲がり具合のある段（[`Curve`]）の長さ（秒）：時間のパラメータ `id` × 10ms を、ブリッジミュートの分だけ
/// 短くしたもの（[`env_coef`] と同じ短縮。曲がり具合が既定のときは使わない）。
pub(super) fn env_secs(pv: ParamView<'_>, id: u8, vel: u8, string: bool) -> f32 {
    let mute = if string { 0.0 } else { mute_amount(pv, vel) };
    pv.raw(id) as f32 * 0.01 * (1.0 - MUTE_SHORTEN * mute) * tone_len(pv)
}

/// 減衰の行き先（`sustain` の高さ。ブリッジミュートが強いほど下がる。物理モデルの弦 `string` では
/// 下げない）。ドラムは使わない。
pub(super) fn sustain_target(pv: ParamView<'_>, vel: u8, string: bool) -> f32 {
    let mute = if string { 0.0 } else { mute_amount(pv, vel) };
    pv.raw(param::SUSTAIN) as f32 / 100.0 * (1.0 - mute)
}

/// 音色がサブオシレーターを重ねられる発振器か（ドラム・サンプラー・ノイズは重ねない）。
pub(super) fn has_sub_tone(tone: u8) -> bool {
    tone_class(tone) == ToneClass::Melodic
}

/// 弓のノイズ（`bow`）とこすれる音（`scratch`）の量。表情（`expr`）に比例させる（弓を軽く当てるほど
/// こすれる音も小さい。`expr` 100 では 1 を掛けるだけで、音は変わらない）。
pub(super) fn bow_amounts(c: &Channel) -> (f32, f32) {
    let expr = c.param(param::EXPR).min(100.0) / 100.0;
    (
        c.param(param::BOW) / 100.0 * expr,
        c.param(param::SCRATCH) / 100.0 * expr,
    )
}

/// LFO の行き先が音程のときの、発振器の高さの倍率（±200 セント）。
pub(super) fn lfo_pitch_k(md: &Mods) -> f32 {
    if md.has(LFO_PITCH) {
        m::exp2(md.sum[LFO_PITCH] * 200.0 / 1200.0)
    } else {
        1.0
    }
}

/// 強弱の幅（`vel_amp`）を変えても音量の変わらない強さ。曲で `v` を書かないときの強さと同じにして、音色の幅を
/// 直しても、ふつうの強さで書いた曲の釣り合いが動かないようにする。
const VEL_AMP_PIVOT: i32 = 12;

/// 強さ `vel`（0〜15）の音量。`v15` = 0dB、1 段ごとに -1.5dB。`v0` は無音。
///
/// `amp`（`vel_amp`、%）は幅を変える：100 で 1 段 1.5dB、[`VEL_AMP_PIVOT`] の音量は変えずに、50 で 1 段 0.75dB、
/// 200 で 1 段 3dB。歪みやコンプで強弱の縮む音色は広げ、弱い音でフィルターが閉じて余分に小さくなる音色は狭めて、
/// どの音色も同じ `v` で同じだけ音量が変わるようにする。
///
/// 毎サンプル呼ぶので、べき乗は表から作る（100 のときの値は式のまま）。
pub(super) fn vel_gain(vel: u8, amp: u32) -> f32 {
    static TABLE: std::sync::OnceLock<[f32; 16]> = std::sync::OnceLock::new();
    let base = match TABLE
        .get_or_init(|| core::array::from_fn(|v| vel_gain_of(v as u8)))
        .get(vel as usize)
    {
        Some(&g) => g,
        None => vel_gain_of(vel),
    };
    if amp == 100 {
        base
    } else {
        base * vel_amp_gain((i32::from(vel) - VEL_AMP_PIVOT) * (amp as i32 - 100))
    }
}

/// `vel_amp` で足す音量。`steps` は 1 段（1.5dB）の 1/100 を 1 とした量。
///
/// 値の組み合わせが多いので、上の桁と下の桁の 2 つの小さな表の積にする。
fn vel_amp_gain(steps: i32) -> f32 {
    const FINE: i32 = 64;
    const COARSE: i32 = 96;
    static TABLE: std::sync::OnceLock<([f32; COARSE as usize], [f32; FINE as usize])> =
        std::sync::OnceLock::new();
    let db = |steps: i32| m::powf(10.0, steps as f32 * 0.015 / 20.0);
    let (coarse, fine) = TABLE.get_or_init(|| {
        (
            core::array::from_fn(|i| db((i as i32 - COARSE / 2) * FINE)),
            core::array::from_fn(|i| db(i as i32)),
        )
    });
    let hi = (steps.div_euclid(FINE) + COARSE / 2).clamp(0, COARSE - 1);
    coarse[hi as usize] * fine[steps.rem_euclid(FINE) as usize]
}

/// 強さ `own` の音を、トラックの強さ `track` の音量の中で元の大きさに保つ倍率（`amp` は `vel_amp`）。`track` が 0
/// （無音）なら 1（トラックごと無音になる）。
pub(super) fn vel_ratio(own: u8, track: u8, amp: u32) -> f32 {
    if own == track || track == 0 {
        1.0
    } else {
        vel_gain(own, amp) / vel_gain(track, amp)
    }
}

/// [`vel_gain`] の、幅を変えないときの式。
fn vel_gain_of(vel: u8) -> f32 {
    if vel == 0 {
        0.0
    } else {
        m::powf(10.0, (vel as f32 - 15.0) * 1.5 / 20.0)
    }
}

/// 最後にかける音量。`lead` は先にかける分（単音は `level * vel_gain`、ポリフォニックは `vel_gain`。
/// ポリフォニックの音ごとの音量は足すときに掛け終えている）。
pub(super) fn final_gain(lead: f32, c: &Channel, md: &Mods) -> f32 {
    let mut g = lead * c.param(param::GAIN) / 100.0;
    if md.has(LFO_VOLUME) {
        g *= md.vol;
    }
    g
}

/// 2 つ目の発振器（層）を `base`（左右）に足す。`osc2` が 0 なら何もしない。ドラム以外に使う。
pub(super) fn add_osc2(
    tone: u8,
    pv: ParamView<'_>,
    osc2_state: &mut Osc2,
    dt: f32,
    md: &Mods,
    osc2: u32,
    base: (f32, f32),
) -> (f32, f32) {
    let (mut l, mut r) = base;
    if osc2 > 0 {
        let carrier = 0.5 * (l + r);
        let (vl, vr) = layer(tone, pv, osc2_state, dt, md, carrier);
        l += vl;
        r += vr;
    }
    (l, r)
}
