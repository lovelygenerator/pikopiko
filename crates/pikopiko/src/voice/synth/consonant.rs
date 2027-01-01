//! 子音と音節の時間の形：子音ごとの声道の形・ノイズ・声の大きさ（[`cons_state`]）、子音の区間と閉鎖の長さ、
//! 促音の閉鎖、拗音の滑り。値は成人男性の声道（`tract` を掛ける前）。

use super::*;

/// 子音の区間の帯域幅。
const BW: [f32; 5] = [80.0, 110.0, 160.0, 200.0, 250.0];
/// 鼻音の帯域幅（鼻腔で山が広く低くなる）。
const NASAL_BW: [f32; 5] = [100.0, 300.0, 300.0, 300.0, 300.0];
/// 軟口蓋（k・g）・歯茎（t・n・s）で口を閉じたときの声道の形。母音はここから滑って始まる。
const VELAR: [f32; 5] = [300.0, 1700.0, 2200.0, 3300.0, 3800.0];
const ALVEOLAR: [f32; 5] = [300.0, 1600.0, 2500.0, 3300.0, 3800.0];
/// 唇（p・b・f）を閉じたときの声道の形。唇を閉じると第 2 フォルマントが下がる（900Hz 付近）。
const LABIAL: [f32; 5] = [250.0, 900.0, 2100.0, 3300.0, 3800.0];
/// 歯茎の後ろ（sh・ch・j）の形。舌の前が「い」に近い所まで上がり、第 2 フォルマントが高い。
const PALATAL: [f32; 5] = [280.0, 2000.0, 2800.0, 3300.0, 3800.0];
/// 拗音の滑りの間の形（y と同じ「い」の口の形）。
const Y_SHAPE: [f32; 5] = [300.0, 2200.0, 2900.0, 3300.0, 3800.0];
/// 鼻にかかった母音の帯域幅（鼻腔へ抜けて母音の山が低く広がる。第 1 フォルマントが最も広がる）。
pub(super) const NASALIZED_BW: [f32; 5] = [220.0, 250.0, 250.0, 280.0, 300.0];
/// 拗音の「い」の口の形を通る長さ（ms）。
const PALATAL_GLIDE_MS: f32 = 40.0;
/// 促音の閉鎖の長さの上限（秒）と、音節の長さに対する割合の上限。短い音符でも母音が残るよう、短いほうにする。
const SOKUON_MAX: f32 = 0.08;
const SOKUON_RATIO: f32 = 0.4;

/// 子音の区間のある時点の状態。
pub(super) struct ConsState {
    /// 声の大きさ（1 で母音と同じ）。
    pub(super) voice: f32,
    /// 破裂・摩擦のノイズの大きさと、その中心（Hz）・幅（Hz）。
    pub(super) noise: f32,
    pub(super) noise_hz: f32,
    pub(super) noise_bw: f32,
    /// 声道の形（母音の代わりに向かう値。`None` は母音に向かう）。
    pub(super) shape: Option<([f32; 5], [f32; 5])>,
    /// 母音を鼻にかける（`shape` が `None` のとき、母音の帯域幅を [`NASALIZED_BW`] に広げる）。撥音の
    /// 鼻にかかった母音だけが使う。
    pub(super) nasalized: bool,
}

const VOWEL_STATE: ConsState = ConsState {
    voice: 1.0,
    noise: 0.0,
    noise_hz: 1000.0,
    noise_bw: 1000.0,
    shape: None,
    nasalized: false,
};

/// 子音の時間の形（音節の頭からの秒 `t`）。値は成人男性の声道（`tract` を掛ける前）。
pub(super) fn cons_state(c: Consonant, t: f32) -> ConsState {
    let ms = t * 1000.0;
    let st = |voice, noise, noise_hz, noise_bw, shape: [f32; 5], bw: [f32; 5]| ConsState {
        voice,
        noise,
        noise_hz,
        noise_bw,
        shape: Some((shape, bw)),
        nasalized: false,
    };
    match c {
        Consonant::K | Consonant::T => {
            let (close, burst, asp, hz, loc) = if c == Consonant::K {
                (45.0, 10.0, 30.0, 2200.0, VELAR)
            } else {
                (40.0, 8.0, 20.0, 4000.0, ALVEOLAR)
            };
            if ms < close {
                st(0.0, 0.0, hz, 1500.0, loc, BW)
            } else if ms < close + burst {
                st(0.0, 1.2, hz, 1800.0, loc, BW)
            } else if ms < close + burst + asp {
                st(0.15, 0.35, hz * 0.8, 2500.0, loc, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::G => {
            if ms < 30.0 {
                let closed = [200.0, 1700.0, 2200.0, 3300.0, 3800.0];
                st(0.12, 0.0, 2000.0, 1500.0, closed, BW)
            } else if ms < 37.0 {
                st(0.3, 0.5, 2000.0, 1500.0, VELAR, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::R => {
            if ms < 25.0 {
                let flap = [300.0, 1400.0, 1900.0, 3100.0, 3700.0];
                st(0.35, 0.0, 1000.0, 1000.0, flap, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::N | Consonant::M => {
            let f2 = if c == Consonant::N { 1400.0 } else { 1000.0 };
            if ms < 60.0 {
                let nasal = [250.0, f2, 2300.0, 3300.0, 3800.0];
                st(0.35, 0.0, 1000.0, 1000.0, nasal, NASAL_BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::Y | Consonant::W => {
            // 接近音：「い」「う」の口の形を短く保ってから母音へ滑る（滑りは母音の 25ms の追従が作る）
            if ms < 45.0 {
                let shape = if c == Consonant::Y {
                    [300.0, 2200.0, 2900.0, 3300.0, 3800.0]
                } else {
                    [320.0, 700.0, 2300.0, 3300.0, 3800.0]
                };
                st(0.8, 0.0, 1000.0, 1000.0, shape, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::S | Consonant::H => {
            let (hz, bw, lvl) = if c == Consonant::S {
                (6000.0, 3500.0, 0.45)
            } else {
                (1800.0, 3000.0, 0.25)
            };
            if ms < 90.0 {
                let w = m::sin(PI * ms / 90.0);
                st(0.0, lvl * w, hz, bw, ALVEOLAR, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::P => {
            // k・t と同じ形を唇で。唇の破裂は口の前に共鳴がないので低く広い（1kHz 付近を中心に広く）
            if ms < 50.0 {
                st(0.0, 0.0, 1200.0, 1500.0, LABIAL, BW)
            } else if ms < 58.0 {
                st(0.0, 1.0, 1200.0, 2200.0, LABIAL, BW)
            } else if ms < 80.0 {
                st(0.15, 0.3, 1100.0, 2500.0, LABIAL, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::D | Consonant::B => {
            // g と同じ短い閉鎖（声帯は弱く鳴り続ける）と弱い破裂を、歯茎（4kHz の破裂）か唇（1kHz の弱い破裂）で
            let (closed, loc, hz, bw, burst) = if c == Consonant::D {
                (
                    [200.0, 1600.0, 2500.0, 3300.0, 3800.0],
                    ALVEOLAR,
                    4000.0,
                    1800.0,
                    0.5,
                )
            } else {
                (
                    [200.0, 850.0, 2100.0, 3300.0, 3800.0],
                    LABIAL,
                    1000.0,
                    1200.0,
                    0.3,
                )
            };
            if ms < 30.0 {
                st(0.12, 0.0, hz, bw, closed, BW)
            } else if ms < 37.0 {
                st(0.3, burst, hz, bw, loc, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::Z | Consonant::J => {
            // 短い閉鎖の後、声を出したまま摩擦する（z は s の高さ、j は sh の高さ）
            let (loc, hz, bw, len) = if c == Consonant::Z {
                (ALVEOLAR, 6000.0, 3500.0, 60.0)
            } else {
                (PALATAL, 3500.0, 2500.0, 55.0)
            };
            if ms < 15.0 {
                st(0.12, 0.0, hz, bw, loc, BW)
            } else if ms < 15.0 + len {
                let w = m::sin(PI * (ms - 15.0) / len);
                st(0.5, 0.3 * w, hz, bw, loc, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::Sh => {
            // s より低い摩擦（2.5〜4.5kHz）。s と同じく山形の大きさで、少し長く強い
            if ms < 100.0 {
                let w = m::sin(PI * ms / 100.0);
                st(0.0, 0.5 * w, 3500.0, 2500.0, PALATAL, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::Ch | Consonant::Ts => {
            // 閉鎖の後、破裂からすぐ摩擦が立ち上がって弱まる（ch は sh の高さ、ts は s の高さ）
            let (loc, hz, bw) = if c == Consonant::Ch {
                (PALATAL, 3500.0, 2500.0)
            } else {
                (ALVEOLAR, 6000.0, 3500.0)
            };
            if ms < 40.0 {
                st(0.0, 0.0, hz, bw, loc, BW)
            } else if ms < 90.0 {
                let w = 1.0 - (ms - 40.0) / 50.0;
                st(0.0, 0.7 * w, hz, bw, loc, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::F => {
            // 両唇の摩擦 ɸ：唇をすぼめた狭めから出る弱く広い帯域のノイズ（h より低く弱い）
            if ms < 80.0 {
                let w = m::sin(PI * ms / 80.0);
                let round = [300.0, 900.0, 2200.0, 3300.0, 3800.0];
                st(0.0, 0.22 * w, 1200.0, 2000.0, round, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::MoraicNasal(n) => {
            // 撥音：音節の全部を鼻音か、鼻にかかった母音にする（母音へは向かわない）
            let shape = match n {
                Nasal::M => [250.0, 1000.0, 2300.0, 3300.0, 3800.0],
                Nasal::N => [250.0, 1400.0, 2300.0, 3300.0, 3800.0],
                Nasal::Ng => [250.0, 1800.0, 2400.0, 3300.0, 3800.0],
                Nasal::Nasalized => {
                    return ConsState {
                        voice: 0.7,
                        nasalized: true,
                        ..VOWEL_STATE
                    }
                }
            };
            st(0.55, 0.0, 1000.0, 1000.0, shape, NASAL_BW)
        }
        Consonant::None => VOWEL_STATE,
    }
}

/// 子音の区間の長さ（ms）。ここから母音に向かう（[`cons_state`] の区切りと同じ値。テストが突き合わせる）。
/// 拗音の滑りはこの後に入る。撥音は音節の全部が子音の区間なので無限。
pub(crate) fn cons_len_ms(c: Consonant) -> f32 {
    match c {
        Consonant::None => 0.0,
        Consonant::K => 85.0,
        Consonant::T => 68.0,
        Consonant::P => 80.0,
        Consonant::G | Consonant::D | Consonant::B => 37.0,
        Consonant::R => 25.0,
        Consonant::N | Consonant::M => 60.0,
        Consonant::Y | Consonant::W => 45.0,
        Consonant::S | Consonant::H => 90.0,
        Consonant::Z => 75.0,
        Consonant::J => 70.0,
        Consonant::Sh => 100.0,
        Consonant::Ch | Consonant::Ts => 90.0,
        Consonant::F => 80.0,
        Consonant::MoraicNasal(_) => f32::INFINITY,
    }
}

/// 子音の頭の閉鎖の長さ（秒）。促音の後の音節は、ここを飛ばして拍の頭で破裂させる（前の音節の終わりが閉鎖）。
/// 閉鎖のない子音は 0。
pub(crate) fn closure_secs(c: Consonant) -> f32 {
    match c {
        Consonant::K => 0.045,
        Consonant::T | Consonant::Ch | Consonant::Ts => 0.040,
        Consonant::P => 0.050,
        Consonant::G | Consonant::D | Consonant::B => 0.030,
        Consonant::Z | Consonant::J => 0.015,
        _ => 0.0,
    }
}

/// 促音で終わる音節の、閉鎖が始まる時刻（音節の頭からの秒）。長さ `seconds` が分からなければ（無限）閉鎖しない。
pub(crate) fn sokuon_closure_at(seconds: f32) -> f32 {
    if seconds.is_finite() {
        seconds - SOKUON_MAX.min(seconds * SOKUON_RATIO)
    } else {
        f32::INFINITY
    }
}

/// 音節のある時点の子音の状態（子音の形と、拗音の滑り）。`t` は子音の時間（促音の後は閉鎖を飛ばした分を足す）。
pub(super) fn syllable_state(fr: &Frame, t: f32) -> ConsState {
    let c = cons_state(fr.consonant, t);
    if fr.palatal && c.shape.is_none() && !c.nasalized {
        // 拗音：子音が終わってから、「い」の口の形を短く保ってから母音へ滑る（y と同じ）
        let since = t * 1000.0 - cons_len_ms(fr.consonant);
        if since < PALATAL_GLIDE_MS {
            return ConsState {
                voice: 0.8,
                noise: 0.0,
                noise_hz: 1000.0,
                noise_bw: 1000.0,
                shape: Some((Y_SHAPE, BW)),
                nasalized: false,
            };
        }
    }
    c
}

/// 子音が有声で始まるか（母音・n・m・r・y・w・g・d・b・z・j・撥音）。なめらかな抑揚で、区切りの音量を
/// 落とさない・入り直さない判定に使う。
pub(crate) fn voiced_start(c: Consonant) -> bool {
    matches!(
        c,
        Consonant::None
            | Consonant::N
            | Consonant::M
            | Consonant::R
            | Consonant::Y
            | Consonant::W
            | Consonant::G
            | Consonant::D
            | Consonant::B
            | Consonant::Z
            | Consonant::J
            | Consonant::MoraicNasal(_)
    )
}
