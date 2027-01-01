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
//!
//! ## 部品
//!
//! 型と口（[`GranularFx`]・[`Effect`] の実装・余韻の見積もり）はここに置き、中身は役目ごとの部品に分ける：
//! 粒の高さ（`pitch`：コードの音・和音の音ごと・音階への丸め）、粒の音量の形と乱数（`window`）、
//! 粒を作って読む所（`spawn`：間隔・位置と高さ・凍結の継ぎ目・バッファと録音の読み出し）。

use crate::mixer::fx::{Effect, GrainSource, Params};
use crate::mixer::m;
use crate::mixer::param;
use pikopiko_runtime::kit::Rng;
use std::sync::Arc;

mod pitch;
mod spawn;
mod window;

use pitch::*;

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
mod tests;
