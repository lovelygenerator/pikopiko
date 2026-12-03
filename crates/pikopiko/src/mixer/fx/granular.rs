//! グラニュラー（トラックごとのインサート。`%grain` でかかり具合、`%gr_*` で粒の形）。
//!
//! ## 何のためにあるか
//!
//! トラックの音を録り続け、そこから短い粒（グレイン）を次々に読み出して、位置・高さ・向き・左右・
//! 音量・タイミングをばらしながら重ね直す。3 つの使い道を 1 つの部品で受け持つ。
//!
//! - **colour bass などの刻んだベース・リード**：数ミリ秒〜数十ミリ秒の粒を、鳴らしている音の高さの
//!   速さで（`%gr_track=1`）並べる。粒の並ぶ速さが音の高さになるので、和音の進行に沿ってブザーの
//!   ような音程感のある質感が動く。粒の中の高さ（`%gr_pitch`）は、音の高さを変えずに声の明るさ
//!   （フォルマント）のように効く。`%gr_align=1` で粒の読み始めを音の 1 周期にそろえると、音程感が
//!   はっきりする。
//! - **きらめき（コードの粒）**：`%gr_chord` で、粒ごとの高さをコードの音から選ぶ（`%gr_crange` で
//!   何オクターブ上まで、`%gr_strum` でランダム・上がる・下がる・往復）。高い音域に散らばるきらめきや、
//!   拍に合わせた（`%gr_sync`）粒のアルペジオになる。
//! - **アンビエントの雲（クラウド）**：長めの粒を数百ミリ秒前の音から読み、`%gr_freeze=1` で録るのを
//!   止めて、伸びるパッドにする。`%gr_pos=値,音長` で読む位置を動かせる。
//!
//! ## なぜこの形か
//!
//! - **トラックごとのインサートにした**：粒の形をトラックごとに変えられ、鳴らしている音の高さ
//!   （和音なら 1 音目）に粒を合わせられる。録るバッファはトラックごとに持つ（[`BUF_SECS`] 秒、
//!   左右。入ってくる音の広がりを保ち、粒は左右とも同じ位置から読む）。
//! - **粒の出し方は 4 通り**（優先順）：音の高さに合わせる（`gr_track`）→ 拍に合わせる（`gr_sync`）→
//!   重なる数で決める（`gr_count`。粒の長さを変えても重なりの数が変わらない）→ 1 秒あたりの数
//!   （`gr_density`、最大 5000。数百以上で粒の並びが音になる）。どれも `gr_tjit` で間隔をばらせる。
//! - **粒の音量の形は立ち上がり・消え際・曲がり具合**（`gr_atk`・`gr_dcy`・`gr_curve`）：既定（50・50・50）
//!   はハン窓と同じ形。両端を短くすると芯の太い刻みに、立ち上がりを 0 にするとアタックの立った粒になる。
//! - **既定ではチェーンの先頭**（`%ord_grain` 0）：発振器の音を刻んでから、歪み・EQ・コンプで
//!   太らせる流れが colour bass の作り方に合うため。
//! - **かかり具合は元の音との混ぜ合わせ**（100 で粒の音だけ）：刻んだ音で元の音を置き換える使い方が
//!   あるため。残響は今までどおり `%rev` などの送りでかける。
//! - **記法は足さない**：すべて `%` パラメータで、動かすのは既存の時間変化だけ。
//!
//! ## 守っている約束
//!
//! - バッファ・粒の表（[`SLOTS`] 個）・窓の表は作るときに確保し、音を作る途中では確保しない。
//!   粒が [`MAX_GRAINS`] 個鳴っているときは、いちばん古い粒を [`STEAL_SECS`] で 0 へ下げてから
//!   消し（途中で切るとプチノイズになる）、新しい粒は空いている枠に作る（消えていく粒の分だけ
//!   枠を多く持つ）。粒が間引かれて刻みにむらが出ないようにするため。
//! - 乱数はシード固定の [`Rng`]（トラックごとに同じシードから。同じ入力ならどの機種でも同じ音）。
//!   指数関数・三角関数・べき乗は `libm`（`m`）。
//! - `%grain` が 0 の間は計算せず元の音をそのまま返すので、使わない曲の音は 1 サンプルも変わらない。
//! - 読む位置は書く位置を追い越さない（追い越すと、まだ録っていない音や古い音へ飛んでプチノイズに
//!   なる）。粒を作るときに、粒の終わりまで書く位置との間が空くように始まりの位置を選ぶ。高すぎて
//!   バッファに収まらない粒は作らない。
//! - 凍結を入れたり外したりすると、バッファの中で「いちばん新しい音」と「いちばん古い音（または
//!   新しく録り始めた音）」が隣り合い、そこを読む粒がプチノイズを拾う（テープの継ぎ目と同じ）。
//!   切り替えたときに継ぎ目の両側を [`SEAM_SECS`] で 0 へ寄せ、継ぎ目で波形が跳ばないようにする。

use crate::mixer::fx::{Effect, GrainSource, Params};
use crate::mixer::m;
use crate::mixer::param;
use pikopiko_runtime::kit::Rng;
use std::sync::Arc;

/// 録っておく長さ（秒）。トラックの数だけ持つので、長すぎないようにしている。
pub(crate) const BUF_SECS: f32 = 3.0;
/// 1 つのトラックで同時に鳴らせる粒の数。超えるときは、いちばん古い粒を短く消して使い回す。
/// 粒の長さ × 粒の数（1 秒あたり）がこれを超える設定では、粒がこの数で頭打ちになる。
pub(crate) const MAX_GRAINS: usize = 64;
/// 粒の枠の数。使い回すために消えていく途中の粒の分だけ、[`MAX_GRAINS`] より多く持つ。
const SLOTS: usize = MAX_GRAINS + 16;
/// 使い回す粒を 0 へ下げる長さ（秒）。
const STEAL_SECS: f32 = 0.002;
/// 窓の表の長さ（ハン窓を表で引き、1 サンプルごとの三角関数を避ける）。
const WIN_LEN: usize = 1024;
/// `%gr_spread` 100 のときの、読む位置のばらつきの幅（秒、前後に）。
const SPREAD_SECS: f32 = 0.5;
/// 乱数のシード（固定。チャンネルの乱数とは別の並び）。
const SEED: u64 = 0x6772_6169_6e5f_7661;
/// 読む位置と書く位置の間にいつも空けるサンプル数（4 点の補間で前後を 2 つずつ読むため）。
const GUARD: f64 = 3.0;
/// 粒の音量の形の力（2 乗の平均）を求めるときに分ける数。
const POWER_STEPS: usize = 256;
/// 凍結の切り替えでできる継ぎ目の両側を 0 へ寄せる長さ（秒）。
const SEAM_SECS: f32 = 0.005;
/// `%gr_track=1` で、鳴らしている音がないとき（高さが 0）に代わりに使う粒の数（1 秒あたり）。
const TRACK_FALLBACK_HZ: f32 = 50.0;
/// 粒の中の高さの上限・下限（半音）。これより外は聞こえ方がほとんど変わらず、バッファにも収まらない。
const MAX_SEMIS: f32 = 48.0;

/// `%gr_chord` の値ごとの、コードの音（根音からの半音、1 オクターブの中）。0 はコードモードなし。
/// 1 = オクターブだけ、2 = 5 度、3 = メジャー、4 = マイナー、5 = sus4、6 = メジャー 7th、
/// 7 = マイナー 7th、8 = セブンス、9 = add9（9 度を 1 オクターブの中の 2 として持つ）、
/// 10 = マイナー 9th、11 = 5 度の積み重ね（0・7・2・9。オクターブを重ねると 5 度ずつ上がる響き）。
const CHORDS: [&[u8]; 12] = [
    &[0],
    &[0],
    &[0, 7],
    &[0, 4, 7],
    &[0, 3, 7],
    &[0, 5, 7],
    &[0, 4, 7, 11],
    &[0, 3, 7, 10],
    &[0, 4, 7, 10],
    &[0, 2, 4, 7],
    &[0, 2, 3, 7, 10],
    &[0, 2, 7, 9],
];
/// コードモードで選べる音の数の上限（4 オクターブ × 5 音 + 一番上の根音）。
const MAX_CHORD_NOTES: usize = 21;

/// `%gr_strum` の値（コードの音の選び方）。
pub(crate) mod strum {
    /// 粒ごとにランダム（和音の雲）。
    pub const RANDOM: u32 = 0;
    /// 低い音から順に（上がるアルペジオ）。
    pub const UP: u32 = 1;
    /// 高い音から順に。
    pub const DOWN: u32 = 2;
    /// 上がって下がる。
    pub const UP_DOWN: u32 = 3;
}

/// 鳴っている 1 つの粒。
#[derive(Clone, Copy, Default)]
struct Grain {
    on: bool,
    /// バッファの中の読む位置（サンプル、端数あり）。
    pos: f64,
    /// 1 サンプルで進む量（負なら逆再生）。
    step: f64,
    /// 鳴らし始めてからのサンプル数と、粒の長さ。
    age: u32,
    len: u32,
    /// 鳴らし始めた時刻の端数（サンプル、0〜1）。粒の間隔の端数の分だけ、粒は前のサンプルの
    /// 途中で始まっている。音量の形はこの分だけ先から読む（音の高さに合わせた刻みが揺れない）。
    t0: f32,
    /// 左右の音量（重なりの数で割った分と音量のばらつきを含む）。
    gain: [f32; 2],
    /// 使い回すために消えていく途中なら、0 になるまでの残りのサンプル数と、その長さ（0 = 消えていない）。
    fade: u32,
    fade_len: u32,
}

/// [`Effect::update`] で読んだ、今のサンプルの粒の形。
#[derive(Clone, Copy, Default)]
struct Shape {
    /// かかり具合（0〜1）。
    mix: f32,
    size_ms: f32,
    /// 粒と粒の間隔（サンプル）。
    interval: f64,
    /// 間隔のばらつき（0〜1、間隔に対する割合）。
    tjit: f32,
    pos: f32,
    spread: f32,
    pitch: f32,
    jitter: f32,
    reverse: f32,
    width: f32,
    /// 音量のばらつき（0〜1）。
    ljit: f32,
    frozen: bool,
    /// 粒の音量の形：立ち上がりと消え際の割合（合わせて 1 以下）、曲がり具合のべき（1 = ハン窓）。
    atk: f32,
    dcy: f32,
    curve: f32,
    /// 粒の音量の形の力（2 乗の平均。ハン窓なら 0.375）。重なる粒の音量をそろえるのに使う。
    power: f32,
    /// コードの種類（0 = なし）、音域（半音）、選び方。
    chord: u32,
    crange: u32,
    strum: u32,
    /// 位相合わせの周期（サンプル、0 = 合わせない）。
    align: f64,
    /// 録音から読む指定（`gr_src`）で、そのスロットが空（何も鳴らさない）。
    src_empty: bool,
    /// `gr_track` が入っている（録音の元の高さと鳴らす音の高さの比で速さを決める）。
    track: bool,
    /// フィードバックの量（0〜0.95）と、粒の高さを丸めるスケール（`gr_quant`、0 = 丸めない）。
    fb: f32,
    quant: u32,
    /// `gr_voices`：粒ごとに和音の音を選ぶ。鳴らしている和音の音の高さと数、1 音目の高さ。
    voices: bool,
    chord_hz: [f32; 8],
    chord_n: usize,
    note_hz: f32,
}

/// トラックのチェーンに入れるグラニュラー。
pub(crate) struct GranularFx {
    /// 録るリングバッファ（左右。入ってくる音の広がりを保つ）。
    buf: Vec<[f32; 2]>,
    /// 次に書く位置。
    write: usize,
    /// 今、凍結しているか（切り替えを見つけて継ぎ目を整えるため）。
    frozen: bool,
    /// 継ぎ目を整える長さ（サンプル）。
    seam: usize,
    /// 録り直し始めてから、入力を 0 から上げていく残りのサンプル数。
    fade_in: usize,
    /// ハン窓の表（`WIN_LEN + 1` 個、0〜1）。
    hann: Vec<f32>,
    grains: [Grain; SLOTS],
    rng: Rng,
    /// 次の粒を作るまでのサンプル数。
    countdown: f64,
    /// コードの音を順に選ぶときの、次の位置（往復では 0〜2n-3 を回る）。
    strum_step: usize,
    shape: Shape,
    /// 粒を読む録音（`gr_src`。ここで持つのは `Arc` の複製で、録音の中身は複製しない）。
    /// あるあいだは入力を録らず、粒は録音から読む。
    src: Option<Arc<[f32]>>,
    /// 録音の 1 サンプルあたり、出力の何サンプル分進むか（録音のレート ÷ 出力のレート）。
    src_ratio: f64,
    /// 録音の元の高さ（Hz。`#sample` の 3 つ目の値。なければ 0）。
    src_root_hz: f32,
    /// 粒の音量の形の力を最後に求めたときの形（立ち上がり・消え際・曲がり具合）と、その力。
    /// 形が変わったときだけ求め直す。
    power_key: [f32; 3],
    power: f32,
    /// 前のサンプルの粒の音（フィードバックで録る側へ戻す）。
    last_wet: [f32; 2],
}

impl GranularFx {
    /// 録るバッファの長さ（サンプル）。
    fn buf_len(sample_rate: u32) -> usize {
        ((BUF_SECS * sample_rate as f32) as usize).max(64)
    }

    /// バッファと窓の表をここで確保する。
    #[cfg(test)]
    pub(crate) fn new(sample_rate: u32) -> Self {
        let mut g = Self::lazy(sample_rate);
        g.prepare_all(sample_rate);
        g
    }

    /// 録るバッファはまだ作らない（窓の表だけ作る）。`%grain` を使うと分かったトラックだけ、鳴らす前に
    /// [`Effect::prepare`] で作る。作るまでは素通し。
    pub(crate) fn lazy(sample_rate: u32) -> Self {
        let n = Self::buf_len(sample_rate);
        let hann = (0..=WIN_LEN)
            .map(|i| 0.5 - 0.5 * m::cos(core::f32::consts::TAU * i as f32 / WIN_LEN as f32))
            .collect();
        GranularFx {
            buf: Vec::new(),
            write: 0,
            frozen: false,
            seam: ((SEAM_SECS * sample_rate as f32) as usize).clamp(1, n / 4),
            fade_in: 0,
            hann,
            grains: [Grain::default(); SLOTS],
            rng: Rng::new(SEED),
            countdown: 0.0,
            strum_step: 0,
            shape: Shape::default(),
            src: None,
            src_ratio: 1.0,
            src_root_hz: 0.0,
            power_key: [-1.0; 3],
            power: 0.375,
            last_wet: [0.0; 2],
        }
    }

    /// 粒を読む録音を切り替える（同じ録音のあいだは何もしない）。切り替わったときは、鳴っている粒を止める
    /// （読む場所の意味が変わるため）。
    fn sync_source(&mut self, src: Option<GrainSource<'_>>, sample_rate: f32) {
        match (src, self.src.as_ref()) {
            (Some(s), Some(cur)) if Arc::ptr_eq(cur, s.data) => {}
            (Some(s), _) => {
                self.src = Some(Arc::clone(s.data));
                self.src_ratio = s.rate as f64 / sample_rate as f64;
                self.src_root_hz = s
                    .root_key
                    .map_or(0.0, |k| 440.0 * m::exp2((k as f32 - 69.0) / 12.0));
                self.grains = [Grain::default(); SLOTS];
            }
            (None, Some(_)) => {
                self.src = None;
                self.grains = [Grain::default(); SLOTS];
            }
            (None, None) => {}
        }
    }

    /// 次の粒で選ぶ和音の音の位置（`n` 個のうち）。`strum` の並び方に従う。
    fn pick_index(&mut self, n: usize, strum_mode: u32) -> usize {
        let i = match strum_mode {
            strum::UP => self.strum_step % n,
            strum::DOWN => n - 1 - self.strum_step % n,
            strum::UP_DOWN if n > 1 => {
                let k = self.strum_step % (2 * n - 2);
                if k < n {
                    k
                } else {
                    2 * n - 2 - k
                }
            }
            strum::UP_DOWN => 0,
            // `strum::RANDOM`（範囲外の値もランダムとして扱う）
            _ => (self.unit() * n as f32) as usize % n,
        };
        self.strum_step = self.strum_step.wrapping_add(1);
        i
    }

    /// `gr_voices` のとき、鳴っている和音の音から次の粒の高さ（Hz）を選ぶ（低い順に並べて `gr_strum` で選ぶ）。
    fn voice_hz(&mut self, s: &Shape) -> Option<f32> {
        if !s.voices || s.chord_n < 2 {
            return None;
        }
        let mut hz = s.chord_hz;
        hz[..s.chord_n].sort_by(f32::total_cmp);
        let i = self.pick_index(s.chord_n, s.strum);
        Some(hz[i])
    }

    /// 0〜1 の一様な乱数。
    fn unit(&mut self) -> f32 {
        (self.rng.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// -1〜1 の一様な乱数。
    fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    /// ハン窓の表を 0〜1 の位置 `t` で引く（直線補間）。
    fn hann_at(&self, t: f32) -> f32 {
        let x = t.clamp(0.0, 1.0) * WIN_LEN as f32;
        let i = (x as usize).min(WIN_LEN - 1);
        let f = x - i as f32;
        self.hann[i] + (self.hann[i + 1] - self.hann[i]) * f
    }

    /// 粒の音量（`t` は粒の中の位置 0〜1）。立ち上がり `atk`・消え際 `dcy` の区間をハン窓の半分で
    /// 上げ下げし、その間は 1。曲がり具合 `curve` はその値のべき（1 ならハン窓のまま、1 より小さいと
    /// 早く上がって遅く下がる＝アタックの立った形、大きいと遅く上がる柔らかい形）。
    /// 既定（0.5・0.5・1）は `t` 全体のハン窓と同じ値になる。
    fn envelope(&self, s: &Shape, t: f32) -> f32 {
        let v = if t < s.atk {
            self.hann_at(t / s.atk * 0.5)
        } else if t > 1.0 - s.dcy {
            self.hann_at(0.5 + (t - (1.0 - s.dcy)) / s.dcy * 0.5)
        } else {
            1.0
        };
        if s.curve == 1.0 {
            v
        } else {
            m::powf(v, s.curve)
        }
    }

    /// 粒の音量の形の力（2 乗の平均）。形が前と同じなら覚えている値を返す（音を作る途中で
    /// 毎回 [`POWER_STEPS`] 回の計算をしないため）。
    fn window_power(&mut self, s: &Shape) -> f32 {
        let key = [s.atk, s.dcy, s.curve];
        if key != self.power_key {
            let sum: f32 = (0..POWER_STEPS)
                .map(|i| {
                    let v = self.envelope(s, (i as f32 + 0.5) / POWER_STEPS as f32);
                    v * v
                })
                .sum();
            self.power_key = key;
            self.power = (sum / POWER_STEPS as f32).max(1e-3);
        }
        self.power
    }

    /// 粒と粒の間隔（サンプル）。優先順は、音の高さに合わせる（`gr_track`）→ 拍に合わせる
    /// （`gr_sync`、16 分音符 ÷ 値）→ 重なる数で決める（`gr_count`、粒の長さ ÷ 数）→
    /// 1 秒あたりの数（`gr_density`）。
    fn interval(p: &Params<'_>, sample_rate: f32) -> f64 {
        let sr = sample_rate as f64;
        let secs = if p.raw(param::GR_TRACK) != 0 {
            let hz = if p.note_hz > 0.0 {
                p.note_hz
            } else {
                TRACK_FALLBACK_HZ
            };
            1.0 / hz as f64
        } else if p.raw(param::GR_SYNC) > 0 {
            60.0 / p.bpm.max(1.0) as f64 / 4.0 / p.raw(param::GR_SYNC) as f64
        } else if p.raw(param::GR_COUNT) > 0 {
            p.get(param::GR_SIZE) as f64 / 1000.0 / p.raw(param::GR_COUNT) as f64
        } else {
            1.0 / p.get(param::GR_DENSITY).max(1.0) as f64
        };
        (secs * sr).max(1.0)
    }

    /// コードモードで、次の粒の高さ（根音からの半音）を選ぶ。音域 `crange` 半音の中のコードの音を
    /// 低い順に並べ、`strum` に従ってランダム・順番に選ぶ。
    fn chord_semis(&mut self, s: &Shape) -> f32 {
        let tones = CHORDS[(s.chord as usize).min(CHORDS.len() - 1)];
        let mut notes = [0u8; MAX_CHORD_NOTES];
        let mut n = 0;
        'oct: for oct in 0..=4u8 {
            for &t in tones {
                let semi = oct * 12 + t;
                if u32::from(semi) > s.crange || n == MAX_CHORD_NOTES {
                    break 'oct;
                }
                notes[n] = semi;
                n += 1;
            }
        }
        let i = self.pick_index(n, s.strum);
        f32::from(notes[i])
    }

    /// 新しい粒を 1 つ作る（空きがなければ作らない）。
    /// `elapsed` は、粒が本当に始まった時刻から今のサンプルまでの端数（0〜1 サンプル）。
    fn spawn(&mut self, sample_rate: f32, elapsed: f64) {
        // 鳴っている粒（消えていく途中のものを除く）が上限なら、いちばん古い粒を短く消していく
        let live = self.grains.iter().filter(|g| g.on && g.fade == 0).count();
        if live >= MAX_GRAINS {
            let oldest = self
                .grains
                .iter_mut()
                .filter(|g| g.on && g.fade == 0)
                .max_by_key(|g| g.age);
            if let Some(g) = oldest {
                let k = ((STEAL_SECS * sample_rate) as u32).max(1);
                g.fade = k;
                g.fade_len = k;
            }
        }
        let Some(slot) = self.grains.iter().position(|g| !g.on) else {
            return;
        };
        let s = self.shape;
        let src_len = self.src.as_ref().map(|d| d.len());
        let n = src_len.unwrap_or(self.buf.len()) as f64;
        let len = ((s.size_ms / 1000.0 * sample_rate) as u32).max(16);
        // 高さ：24 = ずれなし（半音単位）に、コードの音と `gr_jitter` セントのばらつき
        let chord = if s.chord > 0 {
            self.chord_semis(&s)
        } else {
            0.0
        };
        // 和音の音ごと（`gr_voices`）：選んだ音の高さに速さを合わせる。録音から読むときは、
        // `gr_track` なら録音の元の高さとの比で（元の高さがあるとき）、録っている音から読むときは
        // 1 音目との比で決める
        let voice = self.voice_hz(&s);
        let mut pitch_shift = 0.0;
        let target_hz = voice.unwrap_or(s.note_hz);
        if src_len.is_some() {
            if s.track && self.src_root_hz > 0.0 && target_hz > 0.0 {
                pitch_shift = 12.0 * m::ln(target_hz / self.src_root_hz) / core::f32::consts::LN_2;
            }
        } else if let Some(t) = voice {
            if s.note_hz > 0.0 {
                pitch_shift = 12.0 * m::ln(t / s.note_hz) / core::f32::consts::LN_2;
            }
        }
        // 粒の中の高さとばらつきは、スケールを選んでいればその音へ丸める（コードの音と和音の音の分は
        // もともと音階の上にあるので丸めない）
        let own = quantize(s.pitch - 24.0 + s.jitter / 100.0 * self.signed(), s.quant);
        let semis = (own + chord + pitch_shift).clamp(-MAX_SEMIS, MAX_SEMIS);
        let src_ratio = if src_len.is_some() {
            self.src_ratio
        } else {
            1.0
        };
        let ratio = m::exp2(semis / 12.0) as f64 * src_ratio;
        let reverse = self.unit() * 100.0 < s.reverse;
        let pos = if src_len.is_some() {
            // 録音から読む：読む位置 `gr_pos` は録音の長さに対する割合。ばらつきは録音の側のサンプルで測る
            let span = (n - 2.0 * GUARD).max(1.0);
            let spread = (s.spread * SPREAD_SECS * sample_rate * self.signed()) as f64 * src_ratio;
            let start = (GUARD + span * s.pos as f64 + spread).clamp(0.0, n - 1.0);
            let travel = ratio * len as f64;
            let step = if reverse { -ratio } else { ratio };
            ((if reverse { start + travel } else { start }) + step * elapsed).rem_euclid(n)
        } else {
            // 粒の終わりで、書く位置から何サンプル後ろにいるか = 始まり + delta。始まりの端数
            // （`elapsed`、1 サンプルまで）の分も進むので、1 サンプル長い粒として範囲を求める
            let span = len as f64 + 1.0;
            let travel = ratio * span;
            let delta = if reverse { travel } else { -travel } + if s.frozen { 0.0 } else { span };
            let lo = GUARD.max(GUARD - delta);
            let hi = (n - GUARD).min(n - GUARD - delta);
            if hi < lo {
                return;
            }
            let spread = (s.spread * SPREAD_SECS * sample_rate * self.signed()) as f64;
            let base = lo + (hi - lo) * s.pos as f64;
            let mut delay = (base + spread).clamp(lo, hi);
            if s.align > 0.0 {
                // 位相合わせ：読み始めを、書く位置から音の 1 周期の整数倍だけ前にそろえる。音の波形の
                // 同じ所から読み始めるので、重なる粒の位相がそろい、音程感がはっきりする
                let k = (delay / s.align).round();
                delay = [k, k + 1.0, k - 1.0]
                    .into_iter()
                    .map(|k| k * s.align)
                    .find(|d| (lo..=hi).contains(d))
                    .unwrap_or(delay);
            }
            // 粒が始まった時刻（`elapsed` サンプル前）の書く位置から測り、今までに進んだ分を足す
            let step = if reverse { -ratio } else { ratio };
            (self.write as f64 - delay - elapsed + step * elapsed).rem_euclid(n)
        };
        // 左右：`gr_width` の幅でばらす（中央で左右とも 1）。音量：`gr_ljit` の分だけ下げる方向にばらす
        let pan = s.width * self.signed();
        let level = 1.0 - s.ljit * self.unit();
        // 重なる粒の数と粒の音量の形の力（ハン窓なら 0.375）で、粒の音全体の大きさをそろえる。
        // 形を変えても大きさが変わらない。粒の数は MAX_GRAINS で頭打ちになるので、重なりもそこで止める
        let overlap = (len as f64 / s.interval).min(MAX_GRAINS as f64);
        let norm = level / ((overlap * s.power as f64).max(1.0) as f32).sqrt();
        self.grains[slot] = Grain {
            on: true,
            pos,
            step: if reverse { -ratio } else { ratio },
            age: 0,
            len,
            t0: elapsed as f32,
            fade: 0,
            fade_len: 0,
            gain: [(1.0 - pan).sqrt() * norm, (1.0 + pan).sqrt() * norm],
        };
    }

    /// 凍結を切り替えたときに、書く位置の継ぎ目を整える。継ぎ目の前（いちばん新しい音の終わり）を
    /// 0 へ下げ、凍結するなら継ぎ目の後ろ（いちばん古い音の始まり）を 0 から上げる。録り直すなら、
    /// これから録る音を 0 から上げる。どれも [`SEAM_SECS`] の長さで、確保はしない。
    fn mend_seam(&mut self, frozen: bool) {
        let n = self.buf.len();
        let k = self.seam;
        for i in 0..k {
            let gain = i as f32 / k as f32;
            // 継ぎ目の i サンプル前（i = 0 が継ぎ目のすぐ前）
            let before = (self.write + n - 1 - i) % n;
            self.buf[before] = self.buf[before].map(|v| v * gain);
            if frozen {
                let after = (self.write + i) % n;
                self.buf[after] = self.buf[after].map(|v| v * gain);
            }
        }
        self.fade_in = if frozen { 0 } else { k };
    }

    /// バッファの端数の位置を左右とも読む（4 点のエルミート補間）。直線補間より高い音域が
    /// 落ちにくく、粒を高くしたときの折り返しのざらつきも少ない。録音（`gr_src`）はモノラルなので
    /// 左右に同じ値を返す。
    fn read(&self, pos: f64) -> [f32; 2] {
        let f = (pos - pos.floor()) as f32;
        if let Some(src) = self.src.as_deref() {
            let n = src.len();
            let i = pos as usize % n;
            let v = crate::mixer::dsp::hermite(
                [
                    src[(i + n - 1) % n],
                    src[i],
                    src[(i + 1) % n],
                    src[(i + 2) % n],
                ],
                f,
            );
            return [v, v];
        }
        let buf = &self.buf;
        let n = buf.len();
        let i = pos as usize % n;
        let y = [
            buf[(i + n - 1) % n],
            buf[i],
            buf[(i + 1) % n],
            buf[(i + 2) % n],
        ];
        [0, 1].map(|c| crate::mixer::dsp::hermite([y[0][c], y[1][c], y[2][c], y[3][c]], f))
    }
}

/// `gr_quant` の値ごとの音階（主音からの半音、1 オクターブの中）。0 は丸めない。
const SCALES: [&[u8]; 5] = [
    &[],
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    &[0, 2, 4, 5, 7, 9, 11],
    &[0, 2, 3, 5, 7, 8, 10],
    &[0, 2, 4, 7, 9],
];

/// 主音からの高さ `semis`（半音、端数あり）を、`gr_quant` の音階のいちばん近い音へ丸める
/// （`quant` が 0 か範囲外ならそのまま）。
fn quantize(semis: f32, quant: u32) -> f32 {
    let Some(scale) = SCALES.get(quant as usize).filter(|s| !s.is_empty()) else {
        return semis;
    };
    let oct = (semis / 12.0).floor();
    let r = semis - oct * 12.0;
    let near = scale
        .iter()
        .map(|&d| f32::from(d))
        .chain([12.0])
        .min_by(|a, b| (a - r).abs().total_cmp(&(b - r).abs()))
        .unwrap_or(0.0);
    oct * 12.0 + near
}

impl Effect for GranularFx {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        let grain = p.raw(param::GRAIN);
        if grain == 0 {
            return false;
        }
        if self.buf.is_empty() && p.raw(param::GR_SRC) == 0 {
            // 録るバッファを作っていない（使うと知らされていない）：素通し
            return false;
        }
        // LFO・スロットの揺れ（`grain` が 0 のトラックは揺らしても鳴らさない）
        let [pos_mod, size_oct, mix_mod] = p.grain_mod;
        // 立ち上がりと消え際は合わせて粒の長さまで（超えたら割合を保って縮める）。0 の区間は
        // ごく短くして、割り算で無限大にならないようにする
        let (mut atk, mut dcy) = (p.get(param::GR_ATK) / 100.0, p.get(param::GR_DCY) / 100.0);
        if atk + dcy > 1.0 {
            let k = 1.0 / (atk + dcy);
            atk *= k;
            dcy *= k;
        }
        let want = p.raw(param::GR_SRC) > 0;
        self.sync_source(p.grain_src.filter(|_| want), sample_rate);
        let align = if p.raw(param::GR_ALIGN) != 0 && p.note_hz > 0.0 {
            sample_rate as f64 / p.note_hz as f64
        } else {
            0.0
        };
        self.shape = Shape {
            mix: ((grain as f32 + mix_mod) / 100.0).clamp(0.0, 1.0),
            fb: p.get_hi(param::GR_FB).min(95.0) / 100.0,
            quant: p.raw(param::GR_QUANT),
            size_ms: if size_oct != 0.0 {
                (p.get(param::GR_SIZE) * m::exp2(size_oct.clamp(-1.0, 1.0))).clamp(5.0, 500.0)
            } else {
                p.get(param::GR_SIZE)
            },
            interval: Self::interval(p, sample_rate),
            tjit: p.get(param::GR_TJIT) / 100.0,
            pos: ((p.get(param::GR_POS) + pos_mod) / 100.0).clamp(0.0, 1.0),
            spread: p.get(param::GR_SPREAD) / 100.0,
            pitch: p.get(param::GR_PITCH),
            jitter: p.get(param::GR_JITTER),
            reverse: p.get(param::GR_REV),
            width: p.get(param::GR_WIDTH) / 100.0,
            ljit: p.get(param::GR_LJIT) / 100.0,
            frozen: p.raw(param::GR_FREEZE) != 0,
            atk: atk.max(1e-6),
            dcy: dcy.max(1e-6),
            // 50 = 1（ハン窓）、0 = 1/4、100 = 4
            curve: m::exp2((p.get(param::GR_CURVE) - 50.0) / 25.0),
            chord: p.raw(param::GR_CHORD),
            crange: p.raw(param::GR_CRANGE) * 3,
            strum: match p.raw(param::GR_STRUM) {
                v @ (strum::UP | strum::DOWN | strum::UP_DOWN) => v,
                _ => strum::RANDOM,
            },
            align,
            power: 0.0,
            src_empty: want && self.src.as_ref().is_none_or(|d| d.len() < 4),
            track: p.raw(param::GR_TRACK) != 0,
            voices: p.raw(param::GR_VOICES) != 0,
            chord_hz: p.chord_hz,
            chord_n: p.chord_n,
            note_hz: p.note_hz,
        };
        let shape = self.shape;
        self.shape.power = self.window_power(&shape);
        true
    }

    fn process(&mut self, x: [f32; 2], sample_rate: f32) -> [f32; 2] {
        let s = self.shape;
        let from_src = self.src.is_some();
        if s.src_empty {
            // 録音を選んだのにスロットが空：粒は鳴らさず、元の音だけを通す
            return [x[0] * (1.0 - s.mix), x[1] * (1.0 - s.mix)];
        }
        if !from_src && s.frozen != self.frozen {
            self.frozen = s.frozen;
            self.mend_seam(s.frozen);
        }
        if !from_src && !s.frozen {
            // フィードバック：前のサンプルの粒の音をやわらかく丸めて（`v / (1 + |v|)`）足す。
            // 戻す量は 0.95 までなので、回るたびに小さくなって発散しない
            let x = if s.fb > 0.0 {
                let soft = |v: f32| v / (1.0 + v.abs());
                [
                    x[0] + s.fb * soft(self.last_wet[0]),
                    x[1] + s.fb * soft(self.last_wet[1]),
                ]
            } else {
                x
            };
            let input = if self.fade_in > 0 {
                self.fade_in -= 1;
                let k = 1.0 - self.fade_in as f32 / self.seam as f32;
                [x[0] * k, x[1] * k]
            } else {
                x
            };
            self.buf[self.write] = input;
            self.write = (self.write + 1) % self.buf.len();
        }
        self.countdown -= 1.0;
        if self.countdown <= 0.0 {
            // 間隔の端数：粒は `-countdown` サンプル前（0〜1）に始まっている
            self.spawn(sample_rate, (-self.countdown).min(1.0));
            // `gr_tjit` の分だけ次の間隔を前後にばらす（0 なら一定。拍や音の高さに合わせた刻みが
            // ぶれない）
            let next = if s.tjit > 0.0 {
                s.interval * (1.0 + (s.tjit * self.signed()) as f64)
            } else {
                s.interval
            };
            // 音の高さが急に下がって間隔が延びても、溜まった分で粒が続けて出ないようにする
            self.countdown = (self.countdown + next).max(0.0);
        }
        let n = self.src.as_ref().map_or(self.buf.len(), |d| d.len()) as f64;
        let mut wet = [0.0f32; 2];
        for i in 0..SLOTS {
            let g = self.grains[i];
            if !g.on {
                continue;
            }
            let mut w = self.envelope(&s, (g.age as f32 + g.t0) / g.len as f32);
            if g.fade > 0 {
                w *= g.fade as f32 / g.fade_len as f32;
            }
            let v = self.read(g.pos);
            wet[0] += v[0] * w * g.gain[0];
            wet[1] += v[1] * w * g.gain[1];
            let g = &mut self.grains[i];
            g.pos += g.step;
            if g.pos >= n {
                g.pos -= n;
            } else if g.pos < 0.0 {
                g.pos += n;
            }
            g.age += 1;
            if g.fade > 0 {
                g.fade -= 1;
                if g.fade == 0 {
                    g.on = false;
                }
            }
            if g.age >= g.len {
                g.on = false;
            }
        }
        self.last_wet = wet;
        let dry = 1.0 - s.mix;
        [x[0] * dry + wet[0] * s.mix, x[1] * dry + wet[1] * s.mix]
    }

    fn prepare(&mut self, param: usize, value: u32, sample_rate: u32) {
        if param == crate::mixer::param::id8(param::GRAIN) && value > 0 {
            self.prepare_all(sample_rate);
        }
    }

    fn buffer_bytes(&self) -> usize {
        core::mem::size_of_val(self.buf.as_slice())
    }

    fn prepare_all(&mut self, sample_rate: u32) {
        if self.buf.is_empty() {
            self.buf = vec![[0.0; 2]; Self::buf_len(sample_rate)];
            self.write = 0;
        }
    }

    fn clear(&mut self) {
        self.buf.fill([0.0; 2]);
        self.last_wet = [0.0; 2];
        self.write = 0;
        self.frozen = false;
        self.fade_in = 0;
        self.grains = [Grain::default(); SLOTS];
        self.rng = Rng::new(SEED);
        self.countdown = 0.0;
        self.strum_step = 0;
    }
}

/// 音を離してから粒の音が鳴りやむまでの秒数の見積もり（余韻の長さに使う）。`p` はトラックの
/// パラメータ。録ってある音（読む位置の遅れとばらつき）を読み終えるまでと、最後の粒の長さ。
/// 凍結しているときは粒が鳴り続けるので、バッファの長さを足す（全体の余韻の上限で切る）。
pub(crate) fn tail_secs(p: &Params<'_>) -> f32 {
    let size = p.get(param::GR_SIZE) / 1000.0;
    let mut secs = BUF_SECS * p.get(param::GR_POS) / 100.0
        + SPREAD_SECS * p.get(param::GR_SPREAD) / 100.0
        + size;
    if p.raw(param::GR_FREEZE) != 0 || p.raw(param::GR_SRC) != 0 {
        secs += BUF_SECS;
    }
    // フィードバックは戻した音がまた読まれるので、回る数（1 / (1 - fb) 回ほど）だけ長く残る
    let fb = p.get_hi(param::GR_FB) / 100.0;
    if fb > 0.0 && p.raw(param::GR_FREEZE) == 0 && p.raw(param::GR_SRC) == 0 {
        secs /= 1.0 - fb;
    }
    secs.min(BUF_SECS * 2.0)
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for GranularFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(param::GRAIN),
        crate::mixer::param::id8(param::GR_SIZE),
        crate::mixer::param::id8(param::GR_DENSITY),
        crate::mixer::param::id8(param::GR_SYNC),
        crate::mixer::param::id8(param::GR_POS),
        crate::mixer::param::id8(param::GR_SPREAD),
        crate::mixer::param::id8(param::GR_PITCH),
        crate::mixer::param::id8(param::GR_JITTER),
        crate::mixer::param::id8(param::GR_REV),
        crate::mixer::param::id8(param::GR_WIDTH),
        crate::mixer::param::id8(param::GR_FREEZE),
        crate::mixer::param::id8(param::GR_TRACK),
        crate::mixer::param::id8(param::GR_COUNT),
        crate::mixer::param::id8(param::GR_CHORD),
        crate::mixer::param::id8(param::GR_CRANGE),
        crate::mixer::param::id8(param::GR_STRUM),
        crate::mixer::param::id8(param::GR_ATK),
        crate::mixer::param::id8(param::GR_DCY),
        crate::mixer::param::id8(param::GR_CURVE),
        crate::mixer::param::id8(param::GR_TJIT),
        crate::mixer::param::id8(param::GR_LJIT),
        crate::mixer::param::id8(param::GR_ALIGN),
        crate::mixer::param::id8(param::GR_SRC),
        crate::mixer::param::id8(param::GR_VOICES),
        crate::mixer::param::id16(param::GR_FB),
        crate::mixer::param::id16(param::GR_QUANT),
    ];
}

// `va` の曲で確かめるテスト（ミキサーは `va` 以外の音源でも組み込むので、`va` の機能があるときだけ）
#[cfg(all(test, feature = "va"))]
mod tests {
    use super::*;
    use crate::synth::va::VA;

    fn defaults() -> Vec<u32> {
        VA.params.iter().map(|p| p.default).collect()
    }

    const SR: f32 = 48_000.0;

    fn run(g: &mut GranularFx, p: &Params<'_>, x: f32) -> Option<[f32; 2]> {
        g.update(p, SR).then(|| g.process([x, x], SR))
    }

    fn shaped(d: &[u32]) -> GranularFx {
        let mut g = GranularFx::new(48_000);
        g.update(&Params::new(d), SR);
        g
    }

    /// 粒の音の大きさ（RMS）。440Hz のサイン波を 1 秒録りながら鳴らし、後半の 0.5 秒で測る
    /// （読む位置のばらつきは既定のまま。粒どうしの位相がばらけて、重なりが力の和になる）。
    fn wet_rms(set: &[(u8, u32)]) -> f32 {
        let mut d = defaults();
        d[usize::from(param::GRAIN)] = 100;
        for &(id, v) in set {
            d[usize::from(id)] = v;
        }
        let p = Params::new(&d);
        let mut g = GranularFx::new(48_000);
        let mut sum = 0.0f64;
        for i in 0..48_000 {
            let x = m::sin(core::f32::consts::TAU * 440.0 * i as f32 / SR) * 0.5;
            let y = run(&mut g, &p, x).unwrap();
            if i >= 24_000 {
                sum += f64::from(y[0] * y[0] + y[1] * y[1]) / 2.0;
            }
        }
        (sum / 24_000.0).sqrt() as f32
    }

    /// 粒の音量の形を変えても、粒の音全体の大きさは変わらない（形の力で割る）。
    #[test]
    fn envelope_shape_keeps_the_level() {
        let hann = wet_rms(&[(param::GR_COUNT, 8)]);
        for set in [
            [(param::GR_ATK, 0), (param::GR_DCY, 0)],
            [(param::GR_ATK, 5), (param::GR_DCY, 95)],
            [(param::GR_CURVE, 100), (param::GR_COUNT, 8)],
        ] {
            let mut all = vec![(param::GR_COUNT, 8)];
            all.extend_from_slice(&set);
            let r = wet_rms(&all);
            let db = 20.0 * (r / hann).log10();
            // 形の力で割らないと、形によって数 dB ずれる
            assert!(db.abs() < 1.0, "{set:?}: {db:.2} dB");
        }
    }

    /// 粒の始まりの端数：音の高さに合わせた刻みは、間隔の端数を捨てずに並ぶ（粒の間隔の平均が
    /// 音の周期に一致する）。
    #[test]
    fn tracked_grains_keep_the_fractional_interval() {
        let mut d = defaults();
        d[usize::from(param::GRAIN)] = 100;
        d[usize::from(param::GR_TRACK)] = 1;
        let mut p = Params::new(&d);
        p.note_hz = 1234.5;
        let mut g = GranularFx::new(48_000);
        let mut starts = Vec::new();
        for i in 0..4_800 {
            run(&mut g, &p, 0.1);
            for gr in g.grains.iter().filter(|gr| gr.on && gr.age == 1) {
                starts.push(i as f64 - f64::from(gr.t0));
            }
        }
        let period = f64::from(SR) / 1234.5;
        let span = starts.last().unwrap() - starts[0];
        let mean = span / (starts.len() - 1) as f64;
        assert!((mean / period - 1.0).abs() < 1e-3, "{mean} / {period}");
        // 1 つずつの間隔も周期から 1/1000 サンプルの単位でしかずれない
        for w in starts.windows(2) {
            assert!(((w[1] - w[0]) - period).abs() < 1e-3, "{}", w[1] - w[0]);
        }
    }

    /// 左右を別に録る：左だけの音を入れ、粒を左右に散らさなければ（`gr_width` 0）、右には何も出ない。
    #[test]
    fn keeps_the_stereo_image() {
        let mut d = defaults();
        d[usize::from(param::GRAIN)] = 100;
        d[usize::from(param::GR_WIDTH)] = 0;
        let p = Params::new(&d);
        let mut g = GranularFx::new(48_000);
        let (mut l, mut r) = (0.0f32, 0.0f32);
        for i in 0..24_000 {
            let x = m::sin(core::f32::consts::TAU * 220.0 * i as f32 / SR) * 0.5;
            g.update(&p, SR);
            let y = g.process([x, 0.0], SR);
            l = l.max(y[0].abs());
            r = r.max(y[1].abs());
        }
        assert!(l > 0.1, "{l}");
        assert!(r < 1e-6, "{r}");
    }

    /// スケールに丸める：いちばん近い音階の音へ（オクターブをまたいでも）。0 は丸めない。
    #[test]
    fn quantize_rounds_to_the_nearest_scale_note() {
        assert_eq!(quantize(1.4, 0), 1.4);
        assert_eq!(quantize(1.4, 1), 1.0);
        assert_eq!(quantize(1.4, 2), 2.0);
        assert_eq!(quantize(-0.6, 2), -1.0);
        assert_eq!(quantize(5.6, 3), 5.0);
        assert_eq!(quantize(10.0, 4), 9.0);
        assert_eq!(quantize(11.0, 4), 12.0);
        assert_eq!(quantize(-13.2, 1), -13.0);
    }

    /// フィードバック：入力が止まった後も粒の音が長く残り、戻す量が最大でも発散しない。
    #[test]
    fn feedback_lengthens_the_tail_without_blowing_up() {
        let tail = |fb: u32| {
            let mut d = defaults();
            d[usize::from(param::GRAIN)] = 100;
            d[usize::from(param::GR_FB)] = fb;
            let p = Params::new(&d);
            let mut g = GranularFx::new(48_000);
            let (mut late, mut peak) = (0.0f64, 0.0f32);
            for i in 0..48_000 * 6 {
                let x = if i < 24_000 {
                    m::sin(core::f32::consts::TAU * 330.0 * i as f32 / SR) * 0.8
                } else {
                    0.0
                };
                let y = run(&mut g, &p, x).unwrap();
                peak = peak.max(y[0].abs()).max(y[1].abs());
                if i >= 48_000 * 2 {
                    late += f64::from(y[0] * y[0]);
                }
            }
            (late, peak)
        };
        let (dry, _) = tail(0);
        let (wet, peak) = tail(95);
        assert!(wet > dry * 100.0 + 1e-6, "{wet} / {dry}");
        assert!(peak < 4.0, "{peak}");
    }

    /// 粒が足りないとき：いちばん古い粒を短く消して使い回すので、決めた数だけ粒が出続ける
    /// （間引かれない）。同時に鳴る粒は、消えていく途中のものを除いて上限を超えない。
    #[test]
    fn full_grains_are_recycled_instead_of_dropped() {
        let mut d = defaults();
        d[usize::from(param::GRAIN)] = 100;
        d[usize::from(param::GR_SIZE)] = 500;
        d[usize::from(param::GR_DENSITY)] = 400;
        d[usize::from(param::GR_POS)] = 60;
        let p = Params::new(&d);
        let mut g = GranularFx::new(48_000);
        let mut started = 0;
        for i in 0..48_000 * 2 {
            run(&mut g, &p, if i % 100 < 50 { 0.3 } else { -0.3 });
            started += g.grains.iter().filter(|gr| gr.on && gr.age == 1).count();
            let live = g.grains.iter().filter(|gr| gr.on && gr.fade == 0).count();
            assert!(live <= MAX_GRAINS, "{live}");
        }
        // 2 秒で 400 × 2 = 800 粒ほど（使い回さないと、64 粒が 0.5 秒ごとにしか空かず 256 粒ほど）
        assert!(started > 700, "{started}");
    }

    #[test]
    fn off_while_grain_is_zero() {
        let d = defaults();
        let mut g = GranularFx::new(48_000);
        assert_eq!(run(&mut g, &Params::new(&d), 0.5), None);
    }

    #[test]
    fn default_envelope_is_the_hann_window() {
        let mut d = defaults();
        d[param::GRAIN as usize] = 100;
        let g = shaped(&d);
        for i in 0..=100 {
            let t = i as f32 / 100.0;
            assert!((g.envelope(&g.shape, t) - g.hann_at(t)).abs() < 1e-6, "{t}");
        }
    }

    #[test]
    fn envelope_shapes_start_and_end_at_zero() {
        for (atk, dcy, curve) in [(50, 50, 0), (0, 30, 50), (10, 10, 100), (80, 80, 50)] {
            let mut d = defaults();
            d[param::GRAIN as usize] = 100;
            d[param::GR_ATK as usize] = atk;
            d[param::GR_DCY as usize] = dcy;
            d[param::GR_CURVE as usize] = curve;
            let g = shaped(&d);
            let e = |t| g.envelope(&g.shape, t);
            assert!(e(1.0).abs() < 1e-4, "{atk} {dcy} {curve}");
            if atk > 0 {
                assert!(e(0.0).abs() < 1e-4, "{atk} {dcy} {curve}");
            }
            assert!(e(0.5) > 0.5, "{atk} {dcy} {curve}");
        }
    }

    #[test]
    fn spawn_modes_follow_their_priority() {
        // 音の高さに合わせると、粒の間隔は 1 周期（440Hz なら約 109 サンプル）
        let mut d = defaults();
        d[param::GR_TRACK as usize] = 1;
        d[param::GR_SYNC as usize] = 4;
        let p = Params::new(&d).with_grain_ctx(120.0, 440.0);
        assert!((GranularFx::interval(&p, SR) - 48_000.0 / 440.0).abs() < 1e-6);
        // 拍に合わせると 16 分音符 ÷ 値（t120 の 16 分音符は 0.125 秒）
        d[param::GR_TRACK as usize] = 0;
        d[param::GR_COUNT as usize] = 8;
        let interval = GranularFx::interval(&Params::new(&d), SR);
        assert!((interval - 48_000.0 * 0.125 / 4.0).abs() < 1e-6);
        // 重なる数で決めると、粒の長さ（既定 30ms）÷ 数
        d[param::GR_SYNC as usize] = 0;
        let interval = GranularFx::interval(&Params::new(&d), SR);
        assert!((interval - 48_000.0 * 0.030 / 8.0).abs() < 1e-6);
        // どれもなければ 1 秒あたりの数（最大 5000）
        d[param::GR_COUNT as usize] = 0;
        d[param::GR_DENSITY as usize] = 5000;
        let interval = GranularFx::interval(&Params::new(&d), SR);
        assert!((interval - 48_000.0 / 5000.0).abs() < 1e-6);
    }

    #[test]
    fn chord_notes_follow_the_strum() {
        // メジャー（0・4・7）を 1 オクターブ（4 × 3 = 12 半音）まで：0 4 7 12
        let mut d = defaults();
        d[param::GRAIN as usize] = 100;
        d[param::GR_CHORD as usize] = 3;
        for (strum, want) in [
            (strum::UP, [0.0, 4.0, 7.0, 12.0, 0.0, 4.0]),
            (strum::DOWN, [12.0, 7.0, 4.0, 0.0, 12.0, 7.0]),
            (strum::UP_DOWN, [0.0, 4.0, 7.0, 12.0, 7.0, 4.0]),
        ] {
            d[param::GR_STRUM as usize] = strum;
            let mut g = shaped(&d);
            let s = g.shape;
            let got: Vec<f32> = (0..6).map(|_| g.chord_semis(&s)).collect();
            assert_eq!(got, want, "{strum}");
        }
        // ランダムでも、選ぶのはコードの音だけ
        d[param::GR_STRUM as usize] = strum::RANDOM;
        d[param::GR_CRANGE as usize] = 16;
        let mut g = shaped(&d);
        let s = g.shape;
        for _ in 0..200 {
            let semi = g.chord_semis(&s) as u32;
            assert!(semi <= 48 && [0, 4, 7].contains(&(semi % 12)), "{semi}");
        }
    }

    #[test]
    fn reads_never_overtake_the_write_head() {
        // 高く（コードで 4 オクターブ上まで）・長い粒で、凍結しないとき：読む位置は書いた音の範囲に
        // とどまる（収まらない粒は作らない）
        let mut d = defaults();
        d[param::GRAIN as usize] = 100;
        d[param::GR_PITCH as usize] = 48;
        d[param::GR_JITTER as usize] = 100;
        d[param::GR_SIZE as usize] = 500;
        d[param::GR_POS as usize] = 0;
        d[param::GR_SPREAD as usize] = 100;
        d[param::GR_REV as usize] = 50;
        d[param::GR_CHORD as usize] = 11;
        d[param::GR_CRANGE as usize] = 16;
        d[param::GR_TJIT as usize] = 100;
        let p = Params::new(&d);
        let mut g = GranularFx::new(48_000);
        let n = g.buf.len() as f64;
        for i in 0..96_000 {
            run(&mut g, &p, 0.1 + (i % 7) as f32 * 0.01);
            for gr in g.grains.iter().filter(|gr| gr.on) {
                // 書く位置から後ろへ測った距離が 0 より大きく、バッファの長さより小さい
                let behind = (g.write as f64 - gr.pos).rem_euclid(n);
                assert!(behind >= 1.0 && behind <= n - 1.0, "{behind}");
            }
        }
    }

    #[test]
    fn aligned_grains_start_a_whole_number_of_periods_back() {
        let mut d = defaults();
        d[param::GRAIN as usize] = 100;
        d[param::GR_ALIGN as usize] = 1;
        d[param::GR_SPREAD as usize] = 60;
        d[param::GR_POS as usize] = 30;
        let p = Params::new(&d).with_grain_ctx(120.0, 480.0);
        let mut g = GranularFx::new(48_000);
        let n = g.buf.len() as f64;
        let mut seen = 0;
        for _ in 0..20_000 {
            run(&mut g, &p, 0.3);
            for gr in g.grains.iter().filter(|gr| gr.on && gr.age == 1) {
                // 作ったばかりの粒（書いた後に作り、1 サンプル分だけ読み進めている）
                let behind = (g.write as f64 - gr.pos).rem_euclid(n) + 1.0;
                let k = behind / 100.0;
                assert!((k - k.round()).abs() < 1e-6, "{behind}");
                seen += 1;
            }
        }
        assert!(seen > 10);
    }

    #[test]
    fn clear_returns_to_unused_state() {
        let mut d = defaults();
        d[param::GRAIN as usize] = 100;
        d[param::GR_SPREAD as usize] = 80;
        d[param::GR_REV as usize] = 30;
        d[param::GR_CHORD as usize] = 4;
        d[param::GR_STRUM as usize] = strum::UP;
        d[param::GR_LJIT as usize] = 50;
        d[param::GR_TJIT as usize] = 50;
        let p = Params::new(&d);
        let mut g = GranularFx::new(48_000);
        let run_all = |g: &mut GranularFx| {
            (0..20_000)
                .map(|i| run(g, &p, ((i % 50) as f32 / 25.0 - 1.0) * 0.3))
                .collect::<Vec<_>>()
        };
        let first = run_all(&mut g);
        g.clear();
        assert_eq!(run_all(&mut g), first);
    }
}
