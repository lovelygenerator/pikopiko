//! 感覚の言葉のつまみ（[`Character`]）と、[`VoiceParams`] への換算・「どちらが好き？」の候補づくり。
//!
//! 何のためにあるか：好みの声を言葉で説明しにくくても、耳で選んでいけるようにするため。内部の値は 11 個あり、
//! 1 つずつ動かしても「甘くしたい」に届きにくい。そこで、聞こえ方の言葉 1 つに複数の値をまとめて動かす。
//! 換算はここ（本体）だけで行い、エディタなどの使う側は同じ換算を書かない。

use super::VoiceParams;
use pikopiko_runtime::kit::m;

/// 感覚の言葉のつまみ。どれも 0〜100。
///
/// [`Character::default`] は [`VoiceParams::default`]（成人男性の普通の声）にほぼ一致する
/// （`lively` だけ 50 が普通、ほかは 0 が普通）。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Character {
    /// 高さ：0 でド＝130Hz、100 でド＝約 455Hz（指数で動かす。耳には等間隔に聞こえる）。
    pub height: f32,
    /// 大人↔子ども：0 で成人男性の声道、100 で `tract` 1.5（小柄な声）。
    pub youth: f32,
    /// 甘さ：声帯を柔らかく（`oq`↑）、高域の持ち上げを控えめに（`bright`↓）、揺れと子音を小さく。
    pub sweet: f32,
    /// 息っぽさ：息のノイズ（`breath`）。
    pub breathy: f32,
    /// 元気さ：ビブラートを深く速く早めに、揺れを大きく。50 が普通。
    pub lively: f32,
}

pikopiko_runtime::with_setters!(impl Character {
    with_height => height: f32,
    with_youth => youth: f32,
    with_sweet => sweet: f32,
    with_breathy => breathy: f32,
    with_lively => lively: f32,
});

impl Default for Character {
    fn default() -> Self {
        Character {
            height: 0.0,
            youth: 0.0,
            sweet: 0.0,
            breathy: 0.0,
            lively: 50.0,
        }
    }
}

/// 0〜100 を 0〜1 にする（範囲の外は端に寄せる）。
fn unit(v: f32) -> f32 {
    if v.is_finite() {
        (v / 100.0).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

impl Character {
    /// 歌い手の値に換算する。結果はいつも [`VoiceParams::validate`] を通る。
    pub fn to_params(&self) -> VoiceParams {
        let (h, y, s, b, l) = (
            unit(self.height),
            unit(self.youth),
            unit(self.sweet),
            unit(self.breathy),
            unit(self.lively),
        );
        VoiceParams {
            pitch: 130.0 * m::powf(2.0, h * 1.8),
            tract: 1.0 + 0.5 * y,
            open_q: 0.5 + 0.4 * s,
            breath: 0.012 + 0.09 * b,
            bright: 0.9 - 0.3 * s,
            jitter: (0.004 + 0.006 * l) * (1.0 - 0.4 * s),
            shimmer: (0.02 + 0.04 * l) * (1.0 - 0.4 * s),
            vib_cents: 10.0 + 50.0 * l,
            vib_rate: 4.5 + 2.0 * l,
            vib_delay: 0.36 - 0.36 * l,
            cons: 1.0 - 0.4 * s,
            ..VoiceParams::default()
        }
    }

    /// 「どちらが好き？」で選んでいくための、この近くの候補。`seed` が同じなら同じ候補になる。
    ///
    /// それぞれのつまみを ±`spread`（0〜100）の範囲で決まった乱数だけ動かし、0〜100 に収める。
    /// 使う側は 2 つ（`seed` を変えて）作って鳴らし比べ、選んだほうを次の中心にして `spread` を少しずつ狭める
    /// （最初は 30 前後、選ぶたびに 0.8 倍ほど）。
    pub fn variant(&self, seed: u32, spread: f32) -> Character {
        let spread = if spread.is_finite() {
            spread.clamp(0.0, 100.0)
        } else {
            0.0
        };
        let mut x = seed.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
        let mut step = |v: f32| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            let r = x as f32 / u32::MAX as f32 * 2.0 - 1.0;
            (v + r * spread).clamp(0.0, 100.0)
        };
        Character {
            height: step(self.height),
            youth: step(self.youth),
            sweet: step(self.sweet),
            breathy: step(self.breathy),
            lively: step(self.lively),
        }
    }
}
