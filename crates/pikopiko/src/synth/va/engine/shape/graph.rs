//! エンベロープの形を、画面に描くための値の並びにする（[`envelope_shape`]）。
//!
//! ## 何のためにあるか
//!
//! エディタなどの使う側で、音量やフィルターのエンベロープをグラフで見せ、点を動かしてパラメータを
//! 直せるようにしたい。形を使う側で似せて描くと、音源の計算（指数の係数・立ち上がりの直線・
//! ミュートの短縮など）と食い違い、グラフと聴こえる音がずれる。そこで、音源が音を作るときと同じ
//! 部品（音量は `amp_advance`、フィルターと汎用のエンベロープは [`ModEnv`]）を同じ順に 1 サンプルずつ
//! 進め、その値を間引いて返す。式を写さないので、エンジンの計算が変わってもグラフは自動で追従する。
//!
//! ## 形の決め方
//!
//! - 鍵を押してから `hold_s` 秒たったところで離し、さらに `tail_s` 秒進める。
//! - 鳴らす強さは最大（`v15`）、音色は旋律の音色（ドラム・ティンパニ・物理モデルの弦の特別な扱いは
//!   含めない）。ブリッジミュート（`mute`）による短縮は強さ最大で含める。
//! - 値は 0〜1（音量のエンベロープは音量、フィルターのエンベロープは `fenv` に掛ける割合）。
//! - 時間の長さの目安は [`envelope_window`]（立ち上がり＋減衰、余韻のパラメータから決める）。
//!
//! ## 守っている約束
//!
//! - 音源の音は変えない（読むだけ。部品の関数をそのまま呼ぶ）。
//! - パラメータは名前と値の組で受け取り、書いていないものは既定値、`va` にない名前は無視する
//!   （エディタが持つ「今の値の一覧」をそのまま渡せるように）。
//! - 返す点の数は `points` で決まり、計算は `hold_s + tail_s` 秒分のサンプルだけ（確保は結果の 1 回）。

use super::*;

/// 描くエンベロープの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvKind {
    /// 音量のエンベロープ（`attack`・`decay`・`sustain`・`release`）。
    Amp,
    /// フィルターのエンベロープ（`fattack`・`fdecay`・`fsustain`・`frelease`。量は `fenv`）。
    Filter,
    /// 汎用のエンベロープ（0 で `menv1_*`、1 で `menv2_*`）。
    Mod(u8),
}

/// エンベロープの形（[`envelope_shape`] が作る）。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct EnvShape {
    /// 隣り合う点の間の時間（秒）。
    pub step_s: f32,
    /// 値（0〜1）。最初の点が鍵を押した瞬間。
    pub values: Vec<f32>,
    /// 鍵を離した時刻（秒）。
    pub release_s: f32,
}

/// 計算に使うサンプルレート（Hz）。音源の係数はサンプルレートに合わせてあるので、どのレートでも
/// 形は同じ。グラフの細かさには十分な値にする。
const RATE: f32 = 48_000.0;

/// パラメータの名前と値の組から、`va` のパラメータの配列を作る（書いていないものは既定値）。
fn params_of(values: &[(&str, u32)]) -> [u32; param::COUNT] {
    let mut p = [0u32; param::COUNT];
    for (v, info) in p.iter_mut().zip(PARAMS.iter()) {
        *v = info.default;
    }
    for (name, value) in values {
        if let Some(i) = PARAMS.iter().position(|info| info.name == *name) {
            let info = &PARAMS[i];
            p[i] = (*value).clamp(info.min, info.max);
        }
    }
    p
}

/// エンベロープの形を求める：`hold_s` 秒押して離し、さらに `tail_s` 秒進めた値を `points` 個に間引く。
///
/// `points` が 2 未満なら 2 にする。汎用のエンベロープの番号が 0・1 以外なら 1 本目を使う。
pub fn envelope_shape(
    kind: EnvKind,
    values: &[(&str, u32)],
    hold_s: f32,
    tail_s: f32,
    points: usize,
) -> EnvShape {
    let p = params_of(values);
    let hold = (hold_s.max(0.0) * RATE) as usize;
    let total = hold + (tail_s.max(0.0) * RATE) as usize;
    let points = points.max(2);
    let every = (total / (points - 1)).max(1);
    let mut out = Vec::with_capacity(points);
    let mut push = |i: usize, v: f32| {
        if i % every == 0 && out.len() < points {
            out.push(v);
        }
    };
    match kind {
        EnvKind::Amp => {
            let pv = ParamView::of::<AmpEnv>(&p);
            let mut stage = Stage::Attack;
            let mut level = 0.0f32;
            let mut coefs = AmpCoefs::NEW;
            for i in 0..=total {
                push(i, level);
                if i == hold && stage != Stage::Idle {
                    stage = Stage::Release;
                }
                amp_advance(&mut stage, &mut level, pv, 15, false, RATE, 0.0, &mut coefs);
            }
        }
        EnvKind::Filter | EnvKind::Mod(_) => {
            let (rates, attack) = match kind {
                EnvKind::Filter => {
                    let pv = ParamView::of::<FilterEnv>(&p);
                    (EnvRates::filter(pv, RATE), pv.get(param::FATTACK))
                }
                EnvKind::Mod(n) => {
                    let n = usize::from(n.min(1));
                    let pv = ParamView::of::<GeneralEnv>(&p);
                    (EnvRates::general(pv, n, RATE), pv.get(MENV_PARAMS[n][0]))
                }
                EnvKind::Amp => unreachable!(),
            };
            let mut env = ModEnv::IDLE;
            env.start(attack);
            for i in 0..=total {
                push(i, env.value);
                env.step(&rates, i < hold);
            }
        }
    }
    EnvShape {
        step_s: every as f32 / RATE,
        values: out,
        release_s: hold as f32 / RATE,
    }
}

/// グラフに見せる長さの目安（押している秒・離してからの秒）。
///
/// 時間のパラメータは「目標のおよそ 98% まで進む時間」（10ms 単位。係数が時間の 1/4 を時定数に
/// しているため）なので、押している長さは立ち上がり＋減衰に少し足し、離してからは余韻に少し足す。
/// フィルターで余韻が 0（離しても減衰を続ける）のときは減衰の長さを使う。
pub fn envelope_window(kind: EnvKind, values: &[(&str, u32)]) -> (f32, f32) {
    let p = params_of(values);
    let s = |i: usize| p[i] as f32 * 0.01;
    let (a, d, r) = match kind {
        EnvKind::Amp => (
            s(param::ATTACK.into()),
            s(param::DECAY.into()),
            s(param::RELEASE.into()),
        ),
        EnvKind::Filter => {
            let r = s(param::FRELEASE.into());
            let d = s(param::FDECAY.into());
            (s(param::FATTACK.into()), d, if r > 0.0 { r } else { d })
        }
        EnvKind::Mod(n) => {
            let ids = MENV_PARAMS[usize::from(n.min(1))];
            (s(ids[0].into()), s(ids[1].into()), s(ids[3].into()))
        }
    };
    ((a + d).max(0.05) + 0.1, r.max(0.05) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amp_rises_decays_to_sustain_and_releases() {
        let v = [
            ("attack", 10),
            ("decay", 20),
            ("sustain", 50),
            ("release", 30),
        ];
        let s = envelope_shape(EnvKind::Amp, &v, 0.5, 0.5, 101);
        assert_eq!(s.values.len(), 101);
        assert_eq!(s.values[0], 0.0);
        // 100ms で頂点（直線で上がる）
        let top = (0.1 / s.step_s).round() as usize;
        assert!(s.values[top] > 0.98, "{}", s.values[top]);
        // 離す直前は sustain の近く
        let rel = (s.release_s / s.step_s) as usize;
        assert!(
            (s.values[rel - 1] - 0.5).abs() < 0.02,
            "{}",
            s.values[rel - 1]
        );
        // 離して 300ms でほぼ消える
        assert!(*s.values.last().unwrap() < 0.02);
        assert!((s.release_s - 0.5).abs() < 1e-3);
    }

    #[test]
    fn attack_zero_starts_at_full() {
        let s = envelope_shape(EnvKind::Amp, &[("attack", 0)], 0.2, 0.1, 21);
        assert!(s.values[1] > 0.95);
    }

    #[test]
    fn filter_defaults_decay_without_release() {
        // 既定（fattack・fsustain・frelease が 0）：頭で 1、fdecay で 0 へ向かい、離しても減衰を続ける
        let s = envelope_shape(EnvKind::Filter, &[("fdecay", 20)], 0.1, 0.3, 41);
        assert_eq!(s.values[0], 1.0);
        assert!(s.values.windows(2).all(|w| w[1] <= w[0]));
        assert!(*s.values.last().unwrap() < 0.05);
    }

    #[test]
    fn filter_sustain_holds_until_release() {
        let v = [
            ("fattack", 5),
            ("fdecay", 10),
            ("fsustain", 60),
            ("frelease", 20),
        ];
        let s = envelope_shape(EnvKind::Filter, &v, 0.4, 0.4, 81);
        let rel = (s.release_s / s.step_s) as usize;
        assert!(
            (s.values[rel - 1] - 0.6).abs() < 0.02,
            "{}",
            s.values[rel - 1]
        );
        assert!(*s.values.last().unwrap() < 0.02);
    }

    #[test]
    fn mod_envelopes_and_unknown_names() {
        let v = [("menv2_attack", 20), ("menv2_sustain", 100), ("nope", 3)];
        let s = envelope_shape(EnvKind::Mod(1), &v, 0.3, 0.1, 31);
        assert!(s.values[1] < 0.5);
        let rel = (s.release_s / s.step_s) as usize;
        assert!(s.values[rel - 1] > 0.98);
    }

    #[test]
    fn window_follows_the_times() {
        let (h, t) = envelope_window(
            EnvKind::Amp,
            &[("attack", 50), ("decay", 100), ("release", 80)],
        );
        assert!((h - 1.6).abs() < 1e-4, "{h}");
        assert!((t - 0.85).abs() < 1e-4, "{t}");
        // フィルターの余韻 0 は減衰の長さを使う
        let (_, t) = envelope_window(EnvKind::Filter, &[("fdecay", 40)]);
        assert!((t - 0.45).abs() < 1e-4, "{t}");
    }

    #[test]
    fn curves_bend_the_shape_but_keep_the_times() {
        // 立ち上がり 200ms の半分の時刻の値：上に凸は直線より上、下に凸は下。どれも 200ms で 1
        let half = |c: u32| {
            let s = envelope_shape(
                EnvKind::Amp,
                &[("attack", 20), ("acurve", c)],
                0.4,
                0.1,
                401,
            );
            let at = |t: f32| s.values[(t / s.step_s).round() as usize];
            (at(0.1), at(0.205))
        };
        let (lin, lin_end) = half(50);
        let (convex, convex_end) = half(15);
        let (concave, concave_end) = half(85);
        assert!((lin - 0.5).abs() < 0.02, "{lin}");
        assert!(convex > 0.65, "{convex}");
        assert!(concave < 0.35, "{concave}");
        for e in [lin_end, convex_end, concave_end] {
            assert!(e > 0.99, "{e}");
        }
        // 余韻：0 は直線（半分で 0.5 の近く）、大きいほど半分の時刻の値が小さい。どれも 300ms で消える
        let rel = |c: u32| {
            let v = [
                ("attack", 0),
                ("sustain", 100),
                ("release", 30),
                ("rcurve", c),
            ];
            let s = envelope_shape(EnvKind::Amp, &v, 0.1, 0.4, 501);
            let at = |t: f32| s.values[((0.1 + t) / s.step_s).round() as usize];
            (at(0.15), at(0.31))
        };
        let (r0, r0_end) = rel(0);
        let (r80, r80_end) = rel(80);
        assert!((r0 - 0.5).abs() < 0.03, "{r0}");
        assert!(r80 < 0.15, "{r80}");
        assert!(r0_end < 0.01 && r80_end < 0.01, "{r0_end} {r80_end}");
        // フィルターの減衰も同じ部品で曲がる
        let f = |c: u32| {
            let v = [("fdecay", 20), ("fsustain", 0), ("fdcurve", c)];
            let s = envelope_shape(EnvKind::Filter, &v, 0.4, 0.0, 401);
            s.values[(0.1 / s.step_s).round() as usize]
        };
        assert!(
            f(0) > f(50) && f(50) > f(100),
            "{} {} {}",
            f(0),
            f(50),
            f(100)
        );
    }
}
