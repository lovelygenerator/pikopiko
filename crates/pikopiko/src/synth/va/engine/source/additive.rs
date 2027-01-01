//! 加算合成（音色 `@16`、`ADD`）。サイン波を最大 32 本（倍音）重ね、倍音の数・音量の傾き・倍音ごとの
//! 減衰・弦の硬さによる倍音のずれ（非調和性）・ハンマーの打つ位置・二段減衰・音域ごとの減衰を、
//! 数個の「曲線のパラメータ」で決める。ピアノやハープシコードのように、高い倍音（2.5kHz 以上）まで
//! 空気感として必要な音のための部品で、多オペレーターの FM（`@15`、`fmx.rs`）は最大 6 本なので足りない。
//!
//! `@15` とは音色の番号とパラメータの見た目を分けた（倍音ごとの個別のパラメータにすると 160 個を超え、
//! アルゴリズムの表も意味を持たなくなるため）。ユニゾン（`fm_uni`・`fm_det`・`fm_drift`）と
//! 状態の置き場所（[`FmxState`] の中の [`AddState`]）、鳴らしてからの秒数 `md.t` だけで決める減衰の考え方は
//! `@15` と共有する。ポリフォニック・和音・単音のどれでも同じ式で、声ごとの状態が増えない。
//!
//! 守っていること：
//! - 三角関数・指数関数は `m`（`libm`）だけ。1 サンプルごとのサインは、足し算と掛け算だけの多項式
//!   （[`fast_sin`]）で計算する（機種をまたいで同じ音。32 本×ユニゾン×同時発音の数だけ `m::sin` を呼ぶと
//!   重すぎるため）。誤差は約 -75dB で、倍音として聞こえない。
//! - 倍音ごとの音量（減衰・傾き・打つ位置・ナイキストの手前の減らし方）は [`CTRL`] サンプルごとにだけ
//!   決め直し、その間は直線でつなぐ（`exp` などを毎サンプル呼ばない。つなぎ目のプチノイズも出ない）。
//! - 確保しない。位相は無音から鳴らすとき 0 から始める。
//!
//! 倍音の周波数は `n · √(1 + B·n²)`（`B` は `add_inh`）。倍音ごとの音量は `n^(-傾き/6.02)` に、打つ位置の
//! 倍音が弱くなる分（`|sin(π n x)|`）を掛けたもの。時間による減衰は倍音ごとに
//! `(1-w)·e^(-t/τₙ) + w·e^(-t/6τₙ)`（`w` が `add_after`、二段目が余韻の長い音）で、
//! `τₙ = τ₁ · n^(-add_dtilt/50)`、`τ₁` は `add_decay` と音域（`add_key`）で決まる。

use super::*;

/// 倍音の最大の数。
pub(in crate::synth::va::engine) const ADD_PARTIALS: usize = 32;

/// 計算から外す倍音の音量の下限。全倍音のエネルギーを 1 にそろえた中での値で、約 -100dB。
const CULL: f32 = 1.0e-5;

/// 倍音をまとめて計算する組の大きさ（SIMD の幅）。倍音の最大数は、この数の倍数。
const LANES: usize = 8;

/// 倍音ごとの音量を決め直す間隔（サンプル）。
const CTRL: u32 = 32;

/// 音域ごとの減衰（`add_key`）の基準の周波数（Hz）。中央の C。
const REF_HZ: f32 = 261.63;

/// `B` の単位：`add_inh` が 1 増えるごとの `B`。ピアノの中音域は `B` が 4×10⁻⁴ 前後で、`add_inh` 8 に当たる。
const INH_UNIT: f32 = 5.0e-5;

/// 底打ち音の時定数（秒）と、ノイズを低域にしたあとの音量の補正。参考のピアノの打鍵の低域（50〜110Hz）が
/// 約 150ms で落ちるのに合わせた。
const THUMP_TAU: f32 = 0.09;
const THUMP_GAIN: f32 = 1.0;

/// `add_vel` が 100 のとき、一番弱い音（`v0`）で傾きに足す量（dB／オクターブ）。
const VEL_TILT_DB: f32 = 12.0;
/// `add_tilt_key` の、中央のドより低い側の効きの割合。傾きをゆるやかにして高い倍音を増やすと、弦ごとの
/// ずれによる音量の揺れが目立つので、低い側は控えめにする（0.25）。
const TILT_KEY_LOW: f32 = 0.25;

/// 打鍵のノイズ（`add_click`）の時定数（秒）と音量の補正。2〜6kHz の短い粒。
const CLICK_TAU: f32 = 0.008;
const CLICK_GAIN: f32 = 0.6;

/// 響板の共鳴（`add_body`）：鳴らす高さによらず、決まった周波数の帯が膨らむ・凹む。
/// （中心 Hz、幅（オクターブ）、最大の持ち上げ dB）。
const BODY: [(f32, f32, f32); 4] = [
    (130.0, 1.0, 3.0),
    (320.0, 0.7, 6.0),
    (1000.0, 0.6, 3.0),
    (3800.0, 0.8, -5.0),
];

/// 二段減衰の、余韻側の時定数が速い側の何倍か。
const AFTER_RATIO: f32 = 6.0;

/// 加算合成の声 1 つ分の状態。ユニゾン（弦）の数だけ位相を持つ。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct AddState {
    /// 弦ごと・倍音ごとの今の位相を、単位円上の点（sin, cos）で持つ。サインを毎回求めず、1 サンプルごとに
    /// 回転の係数（`rot_c`・`rot_s`）で回す（掛け算 4 回と足し算 2 回）。大きさが少しずつずれるので、
    /// 決め直し（`CTRL` サンプルごと）で 1 に戻す。
    sn: [[f32; ADD_PARTIALS]; FM_MAX_UNISON],
    cs: [[f32; ADD_PARTIALS]; FM_MAX_UNISON],
    /// 弦ごと・倍音ごとの 1 サンプルあたりの回転角の cos と sin（周波数は基本の高さの倍音の次数と
    /// 非調和性と弦のずれで決まり、決め直しのときだけ求める）。
    rot_c: [[f32; ADD_PARTIALS]; FM_MAX_UNISON],
    rot_s: [[f32; ADD_PARTIALS]; FM_MAX_UNISON],
    /// 倍音ごとの今の音量と、1 サンプルあたりの変化量。
    gain: [f32; ADD_PARTIALS],
    step: [f32; ADD_PARTIALS],
    /// 鳴らす倍音の数（ナイキストの手前で打ち切った数）。
    active: usize,
    /// 決め直しからのサンプル数と、最初の 1 回を済ませたか（最初は音量をつながずに置く）。
    counter: u32,
    started: bool,
    /// 底打ち音：ノイズの乱数の状態、2 段の一次ローパスの状態、今の音量と 1 サンプルあたりの変化量。
    rng: u32,
    lp: [f32; 2],
    thump: f32,
    thump_step: f32,
    /// 音ごとの底打ち音の強さの倍率（0〜1。`add_thump_var` が 0 のときは使わない）。
    thump_scale: f32,
    /// 音ごとの乱数の種（倍音ごとのうなりの位相と速さを決める）。
    salt: u32,
    /// 打鍵のノイズ：音量と 1 サンプルあたりの変化量、高域を取り出す・落とす一次ローパスの状態。
    click: f32,
    click_step: f32,
    click_lp: [f32; 2],
    /// 音の高さと設定が変わらない間は変わらない倍音ごとの値の保存（[`StaticLevels`]）。
    stat: StaticLevels,
}

/// 倍音ごとの、時間で変わらない部分（傾き・基音とうなりの補正・打つ位置・響板・減衰の時定数）の保存。
/// `libm` の `powf`・`exp`・`ln` を倍音の数だけ呼ぶ計算なので、音の高さ（`dt`）と、これに効く設定
/// （[`signature`]）が前と同じ間は作り直さず使い回す。弦のゆらぎ（`fm_drift`）があるときは弦の音程が
/// 時間で変わるので使わない。
#[derive(Clone, Copy)]
struct StaticLevels {
    valid: bool,
    sig: [u32; SIG_LEN],
    dt: f32,
    /// 鳴らす倍音の数（ナイキストの手前で打ち切った数）。
    n: usize,
    /// 倍音ごとの音量（打弦・うなり・減衰を掛ける前）と、減衰の時定数（秒）。
    level: [f32; ADD_PARTIALS],
    tau: [f32; ADD_PARTIALS],
    /// 減衰の今の値（速い側・遅い側）と、決め直し 1 回ぶんの減衰率。`exp` を毎回呼ばず掛け算で進める。
    fast: [f32; ADD_PARTIALS],
    slow: [f32; ADD_PARTIALS],
    fast_f: [f32; ADD_PARTIALS],
    slow_f: [f32; ADD_PARTIALS],
    /// 前回の決め直しの時刻（秒）。`synced` が偽なら減衰の値を `exp` で求め直す。
    t_prev: f32,
    synced: bool,
}

impl StaticLevels {
    const fn new() -> StaticLevels {
        StaticLevels {
            valid: false,
            sig: [0; SIG_LEN],
            dt: 0.0,
            n: 0,
            level: [0.0; ADD_PARTIALS],
            tau: [0.0; ADD_PARTIALS],
            fast: [0.0; ADD_PARTIALS],
            slow: [0.0; ADD_PARTIALS],
            fast_f: [0.0; ADD_PARTIALS],
            slow_f: [0.0; ADD_PARTIALS],
            t_prev: 0.0,
            synced: false,
        }
    }
}

impl AddState {
    /// 無音から鳴らすときの状態。
    pub(in crate::synth::va::engine) const fn new() -> AddState {
        AddState {
            sn: [[0.0; ADD_PARTIALS]; FM_MAX_UNISON],
            cs: [[1.0; ADD_PARTIALS]; FM_MAX_UNISON],
            rot_c: [[1.0; ADD_PARTIALS]; FM_MAX_UNISON],
            rot_s: [[0.0; ADD_PARTIALS]; FM_MAX_UNISON],
            gain: [0.0; ADD_PARTIALS],
            step: [0.0; ADD_PARTIALS],
            active: 0,
            counter: 0,
            started: false,
            rng: 0x2545_f491,
            lp: [0.0; 2],
            thump: 0.0,
            thump_step: 0.0,
            thump_scale: 1.0,
            salt: 0,
            click: 0.0,
            click_step: 0.0,
            click_lp: [0.0; 2],
            stat: StaticLevels::new(),
        }
    }

    /// 音ごとの種（発音の通し番号）で乱数の目と底打ち音の強さの倍率を決める。
    /// 同じ番号なら同じ音になる（決定的）。
    pub(in crate::synth::va::engine) fn seed(&mut self, n: u32) {
        let mut x = n.wrapping_mul(2_654_435_761).wrapping_add(0x2545_f491);
        x ^= x >> 15;
        x = x.wrapping_mul(2_246_822_519);
        x ^= x >> 13;
        self.rng = x | 1;
        self.salt = x;
        self.thump_scale = (x >> 8) as f32 / 16_777_216.0;
    }
}

/// 位相（0〜1）のサイン。足し算と掛け算だけの 7 次の多項式（誤差は約 -75dB）。
///
/// 分岐を使わない形にしてある（`if` を `min`・`copysign` に置き換えた）。分岐があると
/// コンパイラが倍音 4〜8 本をまとめて計算（SIMD）できず、1 本ずつの計算になって数倍遅い。
#[inline]
fn fast_sin(phase: f32) -> f32 {
    // 位相を -0.5〜0.5 周にする
    let u = phase - if phase >= 0.5 { 1.0 } else { 0.0 };
    // sin(2πu) は、|u| を 0.25 より大きいとき 0.5-|u| に折り返した v（0〜0.25）と、u の符号で決まる
    let a = u.abs();
    let v = a.min(0.5 - a);
    let x = v * core::f32::consts::TAU;
    let x2 = x * x;
    let y = x * (1.0 + x2 * (-1.0 / 6.0 + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5040.0))));
    y.copysign(u)
}

/// 長さが 8 の倍数の 2 つの配列の内積。8 本の部分和にして、最後に木の形で足す。
#[inline]
fn dot8(sines: &[f32], gain: &[f32]) -> f32 {
    let mut acc = [0.0f32; LANES];
    for (sc, gc) in sines.chunks_exact(LANES).zip(gain.chunks_exact(LANES)) {
        for j in 0..LANES {
            acc[j] += gc[j] * sc[j];
        }
    }
    ((acc[0] + acc[4]) + (acc[1] + acc[5])) + ((acc[2] + acc[6]) + (acc[3] + acc[7]))
}

/// [`signature`] の長さ（効く設定 15 個と、弱い音の柔らかさ・サンプルレート・長さ）。
const SIG_LEN: usize = 18;

/// [`StaticLevels`] に効く設定と、鳴らし方（柔らかさ・サンプルレート）の値そのもの。変わったら作り直す。
/// ハッシュにせず値をそのまま比べるので、取り違えて違う音になることはない。
fn signature(pv: ParamView<'_>, md: &Mods) -> [u32; SIG_LEN] {
    const IDS: [usize; 15] = [
        param::ADD_N as usize,
        param::ADD_TILT as usize,
        param::ADD_HAMMER as usize,
        param::ADD_INH as usize,
        param::ADD_DTILT as usize,
        param::ADD_FUND as usize,
        param::ADD_EVEN as usize,
        param::ADD_BODY as usize,
        param::ADD_DECAY as usize,
        param::ADD_KEY as usize,
        param::FM_UNI as usize,
        param::FM_DET as usize,
        param::FM_DRIFT as usize,
        param::ADD_TILT_KEY as usize,
        param::ADD_INH_KEY as usize,
    ];
    let mut sig = [0u32; SIG_LEN];
    for (o, id) in sig.iter_mut().zip(IDS) {
        *o = pv.raw(id);
    }
    sig[15] = note_softness(pv, md).to_bits();
    sig[16] = md.sr.to_bits();
    sig[17] = pv.raw(param::TONE_LEN);
    sig
}

/// 弱い音の柔らかさ：`add_vel`（加算合成だけの値）と `vel_tone`（どの作り方でも効く値）の和。
fn note_softness(pv: ParamView<'_>, md: &Mods) -> f32 {
    pv.get(param::ADD_VEL) / 100.0 * (1.0 - md.vel) + softness(pv.raw(param::VEL_TONE), md.vel)
}

/// 倍音ごとの音量・周波数の倍率を決め直す。`dt` は鳴らす高さの 1 サンプルあたりの位相の進み。
fn retune(st: &mut AddState, pv: ParamView<'_>, dt: f32, md: &Mods, uni: usize, fresh: bool) {
    let count = (pv.get(param::ADD_N) as usize).clamp(1, ADD_PARTIALS);
    // 強さ連動：弱い音ほど傾きを急にして高い倍音を減らし（こもらせ）、底打ち音も小さくする
    let soft = note_softness(pv, md);
    let tilt_key = pv.raw(param::ADD_TILT_KEY) as f32;
    let inh_key = pv.raw(param::ADD_INH_KEY) as f32;
    let key = pv.get(param::ADD_KEY) / 100.0;
    // 鳴らす高さ（中央のドから何オクターブ上か）。音域で変わる設定のどれかを使うときだけ求める
    let oct = if key > 0.0 || tilt_key != 50.0 || inh_key != 50.0 {
        m::ln((dt * md.sr / REF_HZ).max(1.0e-3)) * core::f32::consts::LOG2_E
    } else {
        0.0
    };
    let mut tilt = (pv.get(param::ADD_TILT) + soft * VEL_TILT_DB) / 6.02;
    if tilt_key != 50.0 {
        // 1 オクターブ上がるごとに、傾きを (add_tilt_key - 50) × 0.2 dB だけ急にする（低い音は倍音が
        // 豊かに、高い音は純音に近く）
        let o = oct.clamp(-4.0, 4.0);
        let o = if o < 0.0 { o * TILT_KEY_LOW } else { o };
        tilt = (tilt + (tilt_key - 50.0) * 0.2 * o / 6.02).max(0.0);
    }
    let hammer = pv.get(param::ADD_HAMMER) / 100.0;
    let mut b = pv.get(param::ADD_INH) * INH_UNIT;
    if inh_key != 50.0 {
        // 1 オクターブ上がるごとに、非調和性が 2^((add_inh_key - 50) / 25) 倍（高い弦ほど硬く、ずれが大きい）
        b *= m::exp2(oct.clamp(-4.0, 4.0) * (inh_key - 50.0) / 25.0);
    }
    let dtilt = pv.get(param::ADD_DTILT) / 50.0;
    let after = pv.get(param::ADD_AFTER) / 100.0;
    let fund = pv.get(param::ADD_FUND);
    let even = pv.get(param::ADD_EVEN);
    let body = pv.get(param::ADD_BODY) / 100.0;
    let beat = pv.get(param::ADD_BEAT) / 100.0;
    let strike = pv.get(param::ADD_STRIKE) / 100.0;
    let mut tau1 = (pv.get(param::ADD_DECAY) * 0.1 * tone_len(pv)).max(0.05);
    if key > 0.0 {
        // 低い音ほど長く、高い音ほど短く（1 オクターブ上がるごとに τ が 2^(-key) 倍）
        tau1 *= m::exp2((-key * oct).clamp(-4.0, 4.0));
    }
    let t = md.t;

    // 弦ごとの音程のずれ（セント）
    let uni_cents = pv.get(param::FM_DET) * 0.6;
    let drift = pv.get(param::FM_DRIFT) / 100.0 * FM_DRIFT_CENTS;
    let mut detune = [1.0f32; FM_MAX_UNISON];
    for (v, d) in detune.iter_mut().enumerate().take(uni) {
        let (spread, _, _) = supersaw_voice(uni, v);
        let mut cents = spread * uni_cents;
        if drift > 0.0 {
            cents += drift * fm_drift(v, t);
        }
        if cents != 0.0 {
            *d = m::exp2(cents / 1200.0);
        }
    }

    // 音の高さと設定が前と同じなら、倍音ごとの時間で変わらない部分（`stat`）と周波数の倍率
    // （`st.rate`）は作り直さない。弦のゆらぎがあるときは音程が時間で変わるので毎回作る
    let sig = signature(pv, md);
    let step_s = CTRL as f32 / md.sr.max(1.0);
    let reuse = drift <= 0.0 && st.stat.valid && st.stat.dt == dt && st.stat.sig == sig;
    if !reuse {
        let mut n_act = 0;
        for n in 0..count {
            let k = (n + 1) as f32;
            let ratio = k * (1.0 + b * k * k).sqrt();
            // 一番高い弦のずれを見込んで、ナイキスト（0.5）の手前 0.1 の幅で減らす
            let top = dt * ratio * detune[..uni].iter().fold(1.0f32, |a, &d| a.max(d));
            let fade = ((0.45 - top) / 0.1).clamp(0.0, 1.0);
            if fade <= 0.0 {
                break;
            }
            n_act = n + 1;
            let mut level = m::powf(k, -tilt) * fade;
            if n == 0 && fund > 0.0 {
                level *= m::exp2(fund / 6.02);
            }
            if even > 0.0 && n % 2 == 1 {
                level *= m::exp2(even / 6.02);
            }
            if hammer > 0.0 {
                // 弦の長さの hammer の位置を打つと、その位置が節になる倍音（k·hammer が整数）が弱まる
                let x = k * hammer * 0.5;
                let frac = x - (x as i32) as f32;
                level *= 0.2 + 0.8 * fast_sin(frac).abs();
            }
            if body > 0.0 {
                // 響板の共鳴：実際の周波数（Hz）を対数で見て、各帯の山・谷を足す
                let hz = (dt * ratio * md.sr).max(1.0);
                let mut db = 0.0f32;
                for &(c, w, g) in BODY.iter() {
                    let d = m::ln(hz / c) * core::f32::consts::LOG2_E / w;
                    db += g * m::exp(-d * d);
                }
                level *= m::exp2(body * db / 6.02);
            }
            st.stat.level[n] = level;
            let tau = tau1 * m::powf(k, -dtilt);
            st.stat.tau[n] = tau;
            st.stat.fast_f[n] = m::exp(-step_s / tau);
            st.stat.slow_f[n] = m::exp(-step_s / (tau * AFTER_RATIO));
            for (v, d) in detune.iter().enumerate().take(uni) {
                // 1 サンプルの回転角（周回の割合 × 2π）。ナイキストを超えないよう 0.49 周で止める
                let a = (dt * ratio * d).min(0.49) * core::f32::consts::TAU;
                st.rot_c[v][n] = m::cos(a);
                st.rot_s[v][n] = m::sin(a);
            }
        }
        st.stat.synced = false;
        st.stat.n = n_act;
        st.stat.valid = drift <= 0.0;
        st.stat.dt = dt;
        st.stat.sig = sig;
    }

    // 時間で変わる部分だけを毎回求める（打弦の直後・うなり・減衰）
    let e30 = if strike > 0.0 { m::exp(-t / 0.03) } else { 0.0 };
    let mut energy = 0.0f32;
    let mut target = [0.0f32; ADD_PARTIALS];
    let active = st.stat.n;
    // 前回から標準の幅（CTRL サンプル）だけ進んだときは掛け算で進める。音の頭・つなぎ・高さの変化で
    // 時刻が飛んだとき（または作り直した直後）は、`exp` で求め直す
    let synced = st.stat.synced && ((t - st.stat.t_prev) - step_s).abs() <= step_s * 0.01;
    for (n, tgt) in target.iter_mut().enumerate().take(active) {
        let k = (n + 1) as f32;
        let mut level = st.stat.level[n];
        if strike > 0.0 && n > 0 {
            // 打弦の直後だけ高い倍音が強く、すぐ収まる（倍音が高いほど大きく、約 30ms で消える）
            level *= 1.0 + strike * 1.5 * (k - 1.0).sqrt() * e30 / 3.0;
        }
        if beat > 0.0 {
            // 倍音ごとに別々の速さ・位相でゆっくり音量が波打つ（複数の弦と振動の向きのうなり）
            let h = st.salt.wrapping_add((n as u32).wrapping_mul(0x9e37_79b1));
            let h = (h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b);
            let h = h ^ (h >> 13);
            let rate = 0.3 + 2.4 * ((h & 0xff) as f32 / 255.0);
            let ph = ((h >> 8) & 0xff) as f32 / 255.0 * core::f32::consts::TAU;
            level *= 1.0 + beat * 0.5 * m::sin(core::f32::consts::TAU * rate * t + ph);
        }
        energy += level * level;
        if synced {
            st.stat.fast[n] *= st.stat.fast_f[n];
            st.stat.slow[n] *= st.stat.slow_f[n];
        } else {
            let tau = st.stat.tau[n];
            st.stat.fast[n] = m::exp(-t / tau);
            st.stat.slow[n] = m::exp(-t / (tau * AFTER_RATIO));
        }
        let (fast, slow) = (st.stat.fast[n], st.stat.slow[n]);
        *tgt = level * ((1.0 - after) * fast + after * slow);
    }
    st.stat.t_prev = t;
    st.stat.synced = true;
    // 回転を繰り返すと点が単位円から少しずつずれるので、決め直しのたびに 1 に戻す（二乗の和が 1 に近い
    // ので、平方根の代わりに 1 次の近似 1.5 - 0.5·|z|² を掛ける）
    for v in 0..uni {
        for (s, c) in st.sn[v][..active].iter_mut().zip(&mut st.cs[v][..active]) {
            let f = 1.5 - 0.5 * (*s * *s + *c * *c);
            *s *= f;
            *c *= f;
        }
    }
    // 音域ごとの音量の補正（add_lev）：50 で補正なし、大きいほど高い音を大きく（1 オクターブあたり ±10dB まで）
    let lev_db = (pv.get(param::ADD_LEV) - 50.0) * 0.2;
    let lev = if lev_db != 0.0 {
        let oct = m::ln((dt * md.sr / REF_HZ).max(1.0e-3)) * core::f32::consts::LOG2_E;
        m::exp2((lev_db * oct).clamp(-24.0, 24.0) / 6.02)
    } else {
        1.0
    };
    let norm = if energy > 0.0 {
        lev / energy.sqrt()
    } else {
        0.0
    };
    // 小さくなった倍音は計算から外す。倍音は高いほど速く減衰するので、聞こえなくなった所から上を
    // 打ち切る（今の音量も目標も CULL 未満の最後の次数まで）。古い音が溜まるペダルの場面で効く
    let active = (0..active)
        .rev()
        .find(|&n| target[n] * norm > CULL || st.gain[n].abs() > CULL)
        .map_or(0, |n| n + 1);
    for (n, ((gain, step), tgt)) in st
        .gain
        .iter_mut()
        .zip(st.step.iter_mut())
        .zip(&target)
        .enumerate()
    {
        let g = if n < active { tgt * norm } else { 0.0 };
        if fresh {
            *gain = g;
            *step = 0.0;
        } else {
            *step = (g - *gain) / CTRL as f32;
        }
    }
    st.active = active;

    // 底打ち音の音量（鳴らしてからの秒数で指数的に減る）
    // 音ごとのばらつき：var が大きいほど、倍率（0〜1）が小さい音は底打ち音が弱くなる
    let var = pv.get(param::ADD_THUMP_VAR) / 100.0;
    let scale = 1.0 - var * 0.9 * (1.0 - st.thump_scale);
    let thump = pv.get(param::ADD_THUMP) / 100.0
        * (1.0 - soft).max(0.0)
        * scale
        * THUMP_GAIN
        * m::exp(-t / THUMP_TAU);
    let click = pv.get(param::ADD_CLICK) / 100.0
        * CLICK_GAIN
        * (0.5 + 0.5 * md.vel)
        * m::exp(-t / CLICK_TAU);
    if fresh {
        st.thump = thump;
        st.thump_step = 0.0;
        st.click = click;
        st.click_step = 0.0;
    } else {
        st.thump_step = (thump - st.thump) / CTRL as f32;
        st.click_step = (click - st.click) / CTRL as f32;
    }
}

/// 加算合成（`@16`）の 1 声：倍音を 8 本ずつの組で足し、各倍音の点を 1 サンプル分回す。
/// 声の高さのずれは倍音の回転（`retune`）に入れてあるので、[`VoiceStep`] は使わない。
struct PartialsWave<'a> {
    state: &'a mut AddState,
    /// 計算する倍音の本数（8 本の組に切り上げたもの）。
    n_act: usize,
}

impl Wave for PartialsWave<'_> {
    #[inline(always)]
    fn sample(&mut self, v: usize, _s: VoiceStep) -> f32 {
        let (state, n_act) = (&mut *self.state, self.n_act);
        let (sn, cs) = (&mut state.sn[v][..n_act], &mut state.cs[v][..n_act]);
        let (rc, rs) = (&state.rot_c[v][..n_act], &state.rot_s[v][..n_act]);
        // 今の点の sin が、この倍音の出力。8 本の部分和にして、最後に木の形で足す（1 本の連鎖だと
        // 前の足し算を待つので遅い）
        let x = dot8(sn, &state.gain[..n_act]);
        // 同じ形の単純なループにして、コンパイラが SIMD にできるようにする
        for (((s, c), &rc), &rs) in sn.iter_mut().zip(cs.iter_mut()).zip(rc).zip(rs) {
            let ns = *s * rc + *c * rs;
            let nc = *c * rc - *s * rs;
            *s = ns;
            *c = nc;
        }
        x
    }
}

/// 1 サンプル（左右）。`state` を進める。`dt` は鳴らす高さの 1 サンプルあたりの位相の進み。
pub(in crate::synth::va::engine) fn additive(
    pv: ParamView<'_>,
    state: &mut AddState,
    dt: f32,
    md: &Mods,
) -> (f32, f32) {
    let uni = (pv.raw(param::FM_UNI) as usize).clamp(1, FM_MAX_UNISON);
    if state.counter % CTRL == 0 {
        let fresh = !state.started;
        retune(state, pv, dt, md, uni, fresh);
        state.started = true;
    }
    state.counter = state.counter.wrapping_add(1);

    let n_act = state.active.div_ceil(LANES) * LANES;
    // 声のずれは倍音の高さに入れてある（`retune`）ので、ここでは左右の位置と音量だけを使う
    let spread = Spread {
        detune_cents: 0.0,
        drift_cents: 0.0,
        ..pv.part::<FmUnisonParams>().spread
    };
    let (mut l, mut r) = stack(
        &FixedVoices { n: uni, t: md.t },
        &mut PartialsWave {
            state: &mut *state,
            n_act,
        },
        spread,
        dt,
    );
    for (g, st) in state.gain.iter_mut().zip(&state.step).take(n_act) {
        *g += st;
    }
    if state.thump > 1.0e-5 || state.thump_step != 0.0 {
        // 底打ち音：白色ノイズを 2 段の一次ローパスで低域にする（中心は add_thump_hz）。低いほどノイズが
        // 細くなって小さくなる分を 2/√係数 で補い、高さを変えても音量がほぼ変わらないようにする。
        // 全弦に共通の中央の音（パンを振らない）。
        let hz = pv.raw(param::ADD_THUMP_HZ) as f32;
        let a = (core::f32::consts::TAU * hz / md.sr.max(1.0)).clamp(1.0e-4, 0.5);
        state.rng = state
            .rng
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let white = (state.rng >> 8) as f32 / 8_388_608.0 - 1.0;
        state.lp[0] += a * (white - state.lp[0]);
        state.lp[1] += a * (state.lp[0] - state.lp[1]);
        let x = state.lp[1] * 2.0 / a.sqrt() * state.thump;
        l += x;
        r += x;
        state.thump += state.thump_step;
    }
    if state.click > 1.0e-5 || state.click_step != 0.0 {
        // 打鍵のノイズ：白色ノイズから 1.5kHz 以下を引き、6kHz 以上を落とした帯域（2〜6kHz）。
        let sr = md.sr.max(1.0);
        let lo = (core::f32::consts::TAU * 1500.0 / sr).clamp(1.0e-4, 0.5);
        let hi = (core::f32::consts::TAU * 6000.0 / sr).clamp(1.0e-4, 0.9);
        state.rng = state
            .rng
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let white = (state.rng >> 8) as f32 / 8_388_608.0 - 1.0;
        state.click_lp[0] += lo * (white - state.click_lp[0]);
        state.click_lp[1] += hi * ((white - state.click_lp[0]) - state.click_lp[1]);
        let x = state.click_lp[1] * state.click;
        l += x;
        r += x;
        state.click += state.click_step;
    }
    (l, r)
}

/// 加算合成（`@16`）が読むパラメータ。重ね方（`fm_uni`・`fm_det`・`fm_drift`・`width`）は倍音の回転を求めるときにも直に読む。
pub(in crate::synth::va::engine) struct Additive;

impl ReadsParams for Additive {
    const USES: &'static [usize] = &[
        id8(param::WIDTH),
        id8(param::FM_UNI),
        id8(param::FM_DET),
        id8(param::FM_DRIFT),
        id8(param::ADD_N),
        id8(param::ADD_TILT),
        id8(param::ADD_DECAY),
        id8(param::ADD_DTILT),
        id8(param::ADD_INH),
        id8(param::ADD_HAMMER),
        id8(param::ADD_AFTER),
        id8(param::ADD_KEY),
        id8(param::ADD_FUND),
        id8(param::ADD_THUMP),
        id8(param::ADD_THUMP_HZ),
        id8(param::ADD_EVEN),
        id8(param::ADD_VEL),
        id16(param::VEL_TONE),
        id16(param::TONE_LEN),
        id8(param::ADD_THUMP_VAR),
        id8(param::ADD_CLICK),
        id8(param::ADD_BODY),
        id8(param::ADD_BEAT),
        id8(param::ADD_STRIKE),
        id8(param::ADD_LEV),
        id16(param::ADD_TILT_KEY),
        id16(param::ADD_INH_KEY),
    ];
}
