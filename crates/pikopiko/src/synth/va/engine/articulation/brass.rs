//! 金管の奏法：ブラッシー（`brass`）、音の終わりの音程（フォール・ドゥイット `fall`）、
//! ミュート（`bmute`）、フラッター（`flutter`）・グロウル（`growl`）。
//!
//! なぜあるか：鋸歯状波とフィルターのエンベロープで作った金管は「シンセのブラス」に聞こえる。
//! 本物の金管との違いの大きいところを、音色を作り直さずに足せる部品にした。どれも 0 のあいだは
//! 何もしない（既存の音は 1 サンプルも変わらない。`tests/va/determinism.rs`）。
//!
//! - **ブラッシー**：金管は強く吹くほど管の中で波が急になり、高い倍音が直線ではなく急に増える
//!   （ff の「バリッ」）。`v`・`expr`・音量のエンベロープの積を「吹く強さ」とし、その `brass_curve`
//!   乗に比例して、波形を急峻にし（サチュレーション）フィルターも開く。吹く強さは一次の遅れで追い、
//!   強く吹くほど速く追う（`brass_lag`）。これで明るさが音量より少し遅れて立つ「パァー」になる。
//! - **フォール・ドゥイット**：音を離した後（余韻の中）で音程を下げる・上げる。離した後には
//!   イベントがないので、文法ではなく音源の中で動かす。`fall_curve` で最後ほど速く落ち、
//!   `fall_fade` で落ちながら消える。
//! - **ミュート**：ストレート・カップ・ハーモン・プランジャーを、固定のハイパス・共鳴・ローパスの
//!   組で近づける。プランジャーとハーモンは `bmute_open` で開け閉めする（ワウ）。
//! - **フラッター・グロウル**：舌の震え（約 20〜40Hz の音量の震え。LFO の上限 20Hz より速い）と、
//!   1 オクターブ下の側帯波とゆっくりした不規則な揺れを足す「うなり」。
//!
//! 守っている約束：オーディオスレッドから毎サンプル呼ばれるので確保しない。三角関数・指数関数は
//! `m` だけ（機種で同じ音）。

use super::*;

/// 吹く強さを追う状態と、離してからの秒数（音ごと。単音はトラック、ポリフォニックは音ごとに持つ）。
#[derive(Debug, Clone, Copy)]
pub(in crate::synth::va::engine) struct BrassState {
    /// 吹く強さ（0〜1）を遅れて追った値。
    pub(in crate::synth::va::engine) drive: f32,
    /// 鍵を離してからの秒数（離していなければ 0）。
    pub(in crate::synth::va::engine) rel_t: f32,
}

impl BrassState {
    pub(in crate::synth::va::engine) const NEW: BrassState = BrassState {
        drive: 0.0,
        rel_t: 0.0,
    };

    /// 1 サンプル進めて、ブラッシーの効き（0〜1）を返す。`target` は今の吹く強さ（0〜1）。
    #[inline]
    pub(in crate::synth::va::engine) fn blare(
        &mut self,
        p: &BrassParams,
        target: f32,
        sr: f32,
    ) -> f32 {
        let target = target.clamp(0.0, 1.0);
        let secs = if target > self.drive {
            // 強く吹くほど速く明るくなる
            p.lag_s * (1.25 - target).max(0.25)
        } else {
            0.02
        };
        self.drive += (target - self.drive) * dsp::coef(secs, sr);
        if self.drive <= 1e-4 {
            return 0.0;
        }
        p.amount * m::powf(self.drive, p.curve)
    }

    /// 離してからの秒数を進める（`released` が偽なら 0 に戻す）。
    #[inline]
    pub(in crate::synth::va::engine) fn step_release(&mut self, released: bool, sr: f32) {
        if released {
            self.rel_t += 1.0 / sr;
        } else {
            self.rel_t = 0.0;
        }
    }
}

/// ブラッシーのパラメータ（0 なら `None`）。
#[derive(Debug, Clone, Copy)]
pub(in crate::synth::va::engine) struct BrassParams {
    pub(in crate::synth::va::engine) amount: f32,
    pub(in crate::synth::va::engine) curve: f32,
    pub(in crate::synth::va::engine) lag_s: f32,
}

impl ReadsParams for BrassParams {
    const USES: &'static [usize] = &[
        id16(param::BRASS),
        id16(param::BRASS_CURVE),
        id16(param::BRASS_LAG),
    ];
}

impl BrassParams {
    pub(in crate::synth::va::engine) fn read(pv: ParamView<'_>) -> Option<Self> {
        let amount = pv.raw(param::BRASS) as f32 / 100.0;
        if amount <= 0.0 {
            return None;
        }
        Some(BrassParams {
            amount,
            curve: pv.raw(param::BRASS_CURVE) as f32 / 10.0,
            // 0〜100 → 約 1ms〜120ms
            lag_s: 0.001 + pv.raw(param::BRASS_LAG) as f32 * 0.0012,
        })
    }
}

/// ブラッシーで波形を急峻にする（強いほど角が立ち、高い倍音が増える）。大きさはほぼ保つ。
#[inline]
pub(in crate::synth::va::engine) fn steepen(x: f32, blare: f32) -> f32 {
    if blare <= 0.0 {
        return x;
    }
    let g = 1.0 + 4.0 * blare;
    m::tanh(x * g) / m::tanh(g)
}

/// ブラッシーでフィルターを開く量（`cutoff` の目盛り、LFO と同じ 64 = 1.0）。
pub(in crate::synth::va::engine) const BRASS_OPEN: f32 = 0.9;

/// フォール・ドゥイットのパラメータ（`fall`・`fall_time`・`fall_curve`・`fall_fade`）。
#[derive(Debug, Clone, Copy)]
pub(in crate::synth::va::engine) struct FallParams {
    /// 落とす（上げる）半音（`fall` − 24。0 なら何もしない）。
    semis: f32,
    /// かける秒数（0.01 秒以上）。
    time: f32,
    /// 曲がり方の指数（1 で直線、大きいほど最後に速く動く）。
    curve: f32,
    /// 落ちきるまでに下げる音量の割合（0〜1）。
    fade: f32,
}

impl ReadsParams for FallParams {
    const USES: &'static [usize] = &[
        id16(param::FALL),
        id16(param::FALL_TIME),
        id16(param::FALL_CURVE),
        id16(param::FALL_FADE),
    ];
}

impl PartParams for FallParams {
    fn read(p: ParamView<'_>) -> Self {
        FallParams {
            semis: p.raw(param::FALL) as f32 - 24.0,
            time: (p.raw(param::FALL_TIME) as f32 * 0.01).max(0.01),
            curve: 1.0 + p.raw(param::FALL_CURVE) as f32 / 25.0,
            fade: p.raw(param::FALL_FADE) as f32 / 100.0,
        }
    }
}

/// 離した後の音程の倍率と音量の倍率（フォール・ドゥイット）。`fall` が 24（なし）か、
/// 離していない（`rel_t` 0）なら (1, 1)。
#[inline]
pub(in crate::synth::va::engine) fn fall(p: &FallParams, rel_t: f32) -> (f32, f32) {
    if p.semis == 0.0 || rel_t <= 0.0 {
        return (1.0, 1.0);
    }
    let frac = (rel_t / p.time).min(1.0);
    let shaped = m::powf(frac, p.curve);
    (m::exp2(p.semis * shaped / 12.0), 1.0 - p.fade * frac)
}

/// 金管の奏法（ブラッシー・フォール・ドゥイット・ミュート・フラッター・グロウル）。
pub(in crate::synth::va::engine) struct Brass;

/// 金管の奏法を使っているかを決めるパラメータ。
pub(in crate::synth::va::engine) struct BrassUse {
    on: bool,
}

impl ReadsParams for BrassUse {
    const USES: &'static [usize] = &[
        id16(param::BRASS),
        id16(param::BMUTE),
        id16(param::FLUTTER),
        id16(param::GROWL),
        id16(param::FALL),
    ];
}

impl PartParams for BrassUse {
    fn read(p: ParamView<'_>) -> Self {
        BrassUse {
            on: p.raw(param::BRASS) > 0
                || p.raw(param::BMUTE) > 0
                || p.raw(param::FLUTTER) > 0
                || p.raw(param::GROWL) > 0
                || p.raw(param::FALL) != FALL_NONE,
        }
    }
}

/// 金管の、1 サンプルに 1 回読む値。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct BrassFrame {
    /// 印が立っているか。
    on: bool,
    /// ブラッシー（使っていなければ `None`）。
    blare: Option<BrassParams>,
    /// フォール・ドゥイット（印が立っていなければ `None`）。
    fall: Option<FallParams>,
}

impl Articulation for Brass {
    const BIT: u8 = extra::BRASS;
    type Use = BrassUse;
    fn in_use(u: &BrassUse) -> bool {
        u.on
    }

    type Voice = BrassState;
    fn of_voice<'v>(v: &'v mut VoiceParts<'_>) -> &'v mut BrassState {
        v.brass
    }

    type Frame = BrassFrame;
    #[inline(always)]
    fn frame(c: &Channel, on: bool) -> BrassFrame {
        BrassFrame {
            on,
            blare: on.then_some(c.brass.params).flatten(),
            fall: on.then(|| read_part(&c.params)),
        }
    }

    /// 離してからの秒数は、使っていないときも進める（途中で使い始めたときに今までと同じになるよう）。
    #[inline(always)]
    fn release(v: &mut BrassState, f: &BrassFrame, released: bool, sr: f32) -> (f32, f32) {
        v.step_release(released, sr);
        match &f.fall {
            Some(p) => fall(p, v.rel_t),
            None => (1.0, 1.0),
        }
    }

    /// ブラッシー：吹く強さに応じて波形を急峻にし、フィルターを開く。
    #[inline(always)]
    fn pre_filter(
        v: &mut BrassState,
        f: &BrassFrame,
        target: f32,
        x: (f32, f32),
        md: &mut Mods,
        sr: f32,
    ) -> (f32, f32) {
        let Some(bp) = &f.blare else {
            return x;
        };
        let blare = v.blare(bp, target, sr);
        md.on |= 1 << LFO_CUTOFF;
        md.sum[LFO_CUTOFF] += blare * BRASS_OPEN;
        (steepen(x.0, blare), steepen(x.1, blare))
    }

    fn touches_mods(f: &BrassFrame) -> bool {
        f.blare.is_some()
    }

    /// ミュート → フラッター → グロウル（`shape` の歪みの後）。
    #[inline(always)]
    fn post_shape(c: &mut Channel, f: &BrassFrame, x: (f32, f32), sr: f32) -> (f32, f32) {
        if f.on {
            VaSynth::brass_post(c, x.0, x.1, sr)
        } else {
            x
        }
    }
}

/// ミュートの種類。
pub(in crate::synth::va::engine) mod mute {
    pub const STRAIGHT: u32 = 1;
    pub const CUP: u32 = 2;
    pub const HARMON: u32 = 3;
    // 4 = プランジャー（ほかの値と同じく `MuteFilters::set` の最後の枝）
}

/// ミュートのフィルター（左右 × ハイパス・共鳴・ローパス）。
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::synth::va::engine) struct MuteFilters {
    hp: [Svf; 2],
    bp: [Svf; 2],
    lp: [Svf; 2],
    /// 共鳴を足す割合・その大きさ・全体の音量の戻し。
    mix: f32,
    peak: f32,
    makeup: f32,
    ready: bool,
}

impl MuteFilters {
    /// 係数を決める。`kind` はミュートの種類、`open` は開き（0〜1）。
    fn set(&mut self, kind: u32, open: f32, sr: f32) {
        // (ハイパス Hz, 共鳴 Hz, 共鳴の鋭さ k, 共鳴の割合, 共鳴の大きさ, ローパス Hz, 音量の戻し)
        let (hp, bp, k, mix, peak, lp, makeup) = match kind {
            mute::STRAIGHT => (450.0, 1800.0, 0.5, 0.6, 2.2, 7000.0, 2.2),
            mute::CUP => (250.0, 1000.0, 0.7, 0.45, 1.6, 2600.0, 1.4),
            mute::HARMON => (800.0, 1300.0 + 900.0 * open, 0.3, 0.8, 2.8, 6500.0, 2.1),
            // プランジャー（4）
            _ => (
                150.0,
                450.0 + 1500.0 * open,
                0.4,
                0.7,
                2.0,
                1200.0 + 5000.0 * open,
                1.3,
            ),
        };
        for s in 0..2 {
            self.hp[s].set(hp, 1.4, sr);
            self.bp[s].set(bp, k, sr);
            self.lp[s].set(lp, 1.2, sr);
        }
        self.mix = mix;
        self.peak = peak;
        self.makeup = makeup;
        self.ready = true;
    }

    /// 左右の 1 サンプルにミュートをかける。`amt` は効き具合（0〜1）。
    fn process(&mut self, l: f32, r: f32, amt: f32) -> (f32, f32) {
        let mut out = [l, r];
        for (s, x) in out.iter_mut().enumerate() {
            let h = self.hp[s].process(*x).hp;
            let b = self.bp[s].process(h).bp;
            let y = h * (1.0 - self.mix) + b * self.peak * self.mix;
            let y = self.lp[s].process(y).lp * self.makeup;
            *x = *x * (1.0 - amt) + y * amt;
        }
        (out[0], out[1])
    }
}

/// フラッター・グロウルの状態（トラックで 1 つ）。
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::synth::va::engine) struct Flutter {
    phase: f32,
    growl_phase: f32,
    growl_lp: f32,
}

impl VaSynth {
    /// 金管の後段（ミュート → フラッター → グロウル）。`shape` の歪みの後に呼ぶ。
    /// どれも 0 なら何もしない。
    pub(in crate::synth::va::engine) fn brass_post(
        c: &mut Channel,
        l: f32,
        r: f32,
        sr: f32,
    ) -> (f32, f32) {
        let (mut l, mut r) = (l, r);
        let kind = c.raw(param::BMUTE);
        if kind > 0 {
            if !c.brass.mute.ready || c.counter % FILTER_UPDATE == 1 {
                let open = c.param(param::BMUTE_OPEN) / 100.0;
                c.brass.mute.set(kind, open, sr);
            }
            let amt = c.param(param::BMUTE_AMT) / 100.0;
            (l, r) = c.brass.mute.process(l, r, amt);
        }
        let flutter = c.param(param::FLUTTER) / 100.0;
        if flutter > 0.0 {
            let rate = c.param(param::FLUTTER_RATE);
            let g = 1.0
                - flutter
                    * 0.75
                    * (0.5 + 0.5 * m::sin(c.brass.flutter.phase * core::f32::consts::TAU));
            dsp::advance(&mut c.brass.flutter.phase, (rate / sr).min(0.49));
            l *= g;
            r *= g;
        }
        let growl = c.param(param::GROWL) / 100.0;
        if growl > 0.0 {
            // 1 オクターブ下で音量を揺らすと、鳴っている音の半分の高さに側帯波ができ、濁る
            let sub = m::sin(c.brass.flutter.growl_phase * core::f32::consts::TAU);
            dsp::advance(
                &mut c.brass.flutter.growl_phase,
                (c.freq * 0.5 / sr).min(0.49),
            );
            // ゆっくりした不規則な揺れ（ノイズを約 25Hz でならす）
            let n = c.noise.next();
            c.brass.flutter.growl_lp += (n - c.brass.flutter.growl_lp) * (25.0 / sr).min(1.0);
            let g = (1.0 + growl * 0.6 * sub) * (1.0 + growl * 2.0 * c.brass.flutter.growl_lp);
            l *= g;
            r *= g;
        }
        (l, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fall_moves_pitch_only_after_release() {
        let mut p = [0u32; param::COUNT];
        p[usize::from(param::FALL)] = 12; // 1 オクターブ下へ
        p[usize::from(param::FALL_TIME)] = 20;
        let f: FallParams = read_part(&p);
        assert_eq!(fall(&f, 0.0), (1.0, 1.0));
        let (k, _) = fall(&f, 0.2);
        assert!((k - 0.5).abs() < 1e-3, "{k}");
        p[usize::from(param::FALL)] = 24;
        assert_eq!(fall(&read_part(&p), 0.2), (1.0, 1.0));
    }

    #[test]
    fn blare_grows_faster_than_linear() {
        let mut p = [0u32; param::COUNT];
        p[usize::from(param::BRASS)] = 100;
        p[usize::from(param::BRASS_CURVE)] = 25;
        p[usize::from(param::BRASS_LAG)] = 0;
        let bp = BrassParams::read(ParamView::of::<BrassParams>(&p)).unwrap();
        let settle = |t: f32| {
            let mut s = BrassState::NEW;
            let mut b = 0.0;
            for _ in 0..4800 {
                b = s.blare(&bp, t, 48_000.0);
            }
            b
        };
        let (half, full) = (settle(0.5), settle(1.0));
        assert!(full > half * 4.0, "{half} {full}");
    }
}

/// 金管の奏法のトラックの状態（単音・パラフォニックの和音。ポリフォニックは吹く強さを音ごとに持つ）。
///
/// 何のためにあるか：金管の奏法だけが使う状態を `Channel` の中で 1 つにまとめる。どの奏法も既定値では
/// 計算を省くので、金管を使わない曲では読み書きしない。
#[derive(Clone)]
pub(in crate::synth::va::engine) struct BrassPlay {
    /// 吹く強さの追従と離してからの秒数（ブラッシー・フォール・ドゥイット）。
    pub(in crate::synth::va::engine) blow: BrassState,
    /// ミュートのフィルター（6 つ、約 0.2KB）。`Channel` をスタックで大きくしないようヒープに置く
    /// （作るときだけ確保し、`render` では確保しない）。
    pub(in crate::synth::va::engine) mute: Box<MuteFilters>,
    /// フラッター・グロウル。
    pub(in crate::synth::va::engine) flutter: Flutter,
    /// ブラッシーのパラメータ（[`BrassParams::read`]。`brass` が 0 なら `None`）。
    ///
    /// 1 サンプルごとに読み直さないよう、パラメータを書くたびに `Channel::refresh_extras` で決め直す
    /// （パラメータを書き換える道はそこだけ）。値は読み直したときと同じ。
    pub(in crate::synth::va::engine) params: Option<BrassParams>,
}

impl BrassPlay {
    pub(in crate::synth::va::engine) fn new() -> Self {
        BrassPlay {
            blow: BrassState::NEW,
            mute: Box::default(),
            flutter: Flutter::default(),
            params: None,
        }
    }
}
