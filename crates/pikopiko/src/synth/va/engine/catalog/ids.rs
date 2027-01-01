//! `va` の音色の番号（`@n`）と音色の分類。パラメータの番号は `params.rs`（一覧から作る）。
//!
//! 音色の番号は MML の `@n` とイベント列の中身が共有する約束なので、**新しいものは必ず末尾に足し、
//! 既存の番号は変えない**（ほかの部品は `engine::tone` として使う。出し直しは `engine/mod.rs`）。
//! 番号・分類・発振器の組み合わせは 1 つの一覧（`tones!`）に書き、そこから定数と定義の表を作る。

/// 音色の一覧：番号（`@n`）・分類・旋律の発振器の組み合わせを 1 行ずつ並べる。
///
/// 何のためにあるか：音色を足すたびに、番号の定数・分類の `match`・発振器の振り分け・音源の説明の一覧を
/// 別々に直さずに済むようにする。旋律の音色は「波形 × 重ね方」の組み合わせ（[`Osc`]）なので、既存の波形と
/// 重ね方の組み合わせで作れる音色（矩形波を重ねるスーパーパルスなど）は、この一覧に 1 行足すだけで鳴る。
///
/// 約束：
/// - 番号は 0 から順に並べる（並びと番号がずれるとビルドが止まる）。新しい音色は末尾に足し、既存の番号は変えない
/// - 行の形は `名前 = 番号 : 分類` か `名前 = 番号 : 分類 (発振器)`。発振器を書かない行は [`Osc::None`]
///   （旋律の発振器を使わない音色。ドラム・ノイズ・物理モデルなど。音は分類ごとの部品が作る）
/// - 分類が `Melodic` の行には発振器を書く（`every_melodic_tone_has_an_oscillator` が見張る）
macro_rules! tones {
    ($( $(#[$m:meta])* $name:ident = $id:literal : $class:ident $( ( $($osc:tt)+ ) )? ;)*) => {
        /// 音色の番号(`@n`)。
        pub mod tone {
            $( $(#[$m])* pub const $name: u8 = $id; )*
            /// 音色の数（番号は 0 から `COUNT - 1`）。
            pub(crate) const COUNT: usize = [$($id),*].len();
        }

        /// 番号順の音色の定義（[`tone_def`] で引く）。
        const DEFS: [ToneDef; tone::COUNT] = [
            $( ToneDef { class: ToneClass::$class, osc: tones!(@osc $( $($osc)+ )?) }, )*
        ];

        // 番号は並びの順と同じにする（途中を飛ばしたり入れ替えたりしない）
        const _: () = {
            let ids: [u8; tone::COUNT] = [$($id),*];
            let mut i = 0;
            while i < ids.len() {
                assert!(ids[i] as usize == i, "音色の番号は 0 から順に並べる");
                i += 1;
            }
        };
    };
    (@osc) => { Osc::None };
    (@osc $($osc:tt)+) => { Osc::$($osc)+ };
}

tones! {
    SAW = 0 : Melodic (Saw);
    /// 鋸歯状波を `voices` 声重ねる（既定の音色）。
    SUPERSAW = 1 : Melodic (Stack(StackWave::Saw, StackVoicing::Cached, Breadth::Wide));
    SQUARE = 2 : Melodic (Pulse);
    SINE = 3 : Melodic (Sine);
    NOISE = 4 : Noise;
    KICK = 5 : Drum;
    CLAP = 6 : Drum;
    HAT = 7 : Drum;
    SNARE = 8 : Drum;
    TOM = 9 : Drum;
    CYMBAL = 10 : Drum;
    KICK808 = 11 : Drum;
    /// 2 オペレーターの FM（ベル・オルゴール・マレットなど）。
    FM = 12 : Melodic (Stack(StackWave::FmPair, StackVoicing::Fixed, Breadth::Plain));
    /// ウェーブテーブル（表の種類 `wt`、表の中の位置 `wt_pos`、位相のゆがみ `wt_warp`。
    /// `voices`・`detune`・`width` でスーパーソウと同じく重ねられる）。
    WAVETABLE = 13 : Melodic (Stack(StackWave::Table, StackVoicing::Cached, Breadth::Plain));
    /// サンプラー：登録した録音を音符の高さで鳴らす（[`crate::synth::va::VaSynth::set_sample`]）。
    SAMPLER = 14 : Sampler;
    /// 多オペレーターの FM（2〜3 本、アルゴリズムで接続。オペレーターごとに比・深さ・減衰を持つ）。
    FMX = 15 : Melodic (Fmx);
    /// 加算合成（サイン波を最大 32 本、倍音の次数・音量の傾き・減衰の傾き・非調和性などの曲線で決める。ピアノなど）。
    ADD = 16 : Melodic (Add);
    /// 物理モデルの弦（遅延線のループで、はじいた弦を鳴らす。`waveguide.rs`）。
    STRING = 17 : String;
    /// ノイズ（息）で鳴らす管（共鳴の束か、管の導波管とジェット。`tube.rs`）。
    TUBE = 18 : Tube;
    /// ティンパニ（膜のモードを共振器で鳴らす。叩き足しても鳴りが途切れない。`timpani.rs`）。
    TIMPANI = 19 : Timpani;
    /// スーパーパルス：矩形波（幅は `pw`）を `voices` 声重ねる。重ね方・広がり・最初の位相はスーパーソウと同じ。
    SUPERPULSE = 20 : Melodic (Stack(StackWave::Pulse, StackVoicing::Cached, Breadth::Wide));
    /// リム（808 系の 2 つの共振とクリック。サイドスティック・リムショット）。
    RIM = 21 : Drum;
    /// カウベル（808 系の 2 つの矩形波をバンドパスに通し、2 段で減衰）。
    COWBELL = 22 : Drum;
    /// シェイカー（高い帯域のノイズ。立ち上がりを数 ms 丸める）。
    SHAKER = 23 : Drum;
    /// タンバリン（高い金属成分とノイズを、間隔のずれた 3 回のバーストで鳴らす）。
    TAMBOURINE = 24 : Drum;
    /// ライド（シンバルより低い比の金属成分に、ベルの成分を足す）。
    RIDE = 25 : Drum;
    /// リードで鳴らす管（バグパイプ・ショームなど）と自由リード（アコーディオンなど）。`reed.rs`。
    REED = 26 : Reed;
}

/// 旋律の音色の発振器（[`tones!`] の一覧の 1 行が持つ組み合わせ）。
///
/// 1 声で鳴らす単純な波形・多オペレーターの FM・加算合成のように、それだけで完結する源と、
/// 「1 声の波形 × 声の重ね方」の組み合わせ（`Stack`）がある。`Stack` の波形と重ね方は `source/unison.rs` の
/// `Wave`・`Voicing` の実装に対応し、`source/osc/melodic.rs` の `melodic` が組み合わせて鳴らす。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::synth::va::engine) enum Osc {
    /// 旋律の発振器を使わない（分類ごとの部品が音を作る）。
    None,
    /// 鋸歯状波 1 声。
    Saw,
    /// 矩形波 1 声（幅は `pw`）。
    Pulse,
    /// サイン波 1 声。
    Sine,
    /// 多オペレーターの FM（`source/fmx.rs`）。声ごとの経過時間で減衰する。
    Fmx,
    /// 加算合成（`source/additive.rs`）。声ごとの経過時間で減衰する。
    Add,
    /// 1 声の波形を重ね方に従って重ねる。
    Stack(StackWave, StackVoicing, Breadth),
}

/// 重ねる 1 声の波形（`source/unison.rs` の `Wave` の実装）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::synth::va::engine) enum StackWave {
    /// 鋸歯状波（`SawWave`）。
    Saw,
    /// 矩形波（`PulseWave`。幅は `pw`、LFO の行き先 `pw` も効く）。
    Pulse,
    /// 2 オペレーターの FM（`FmPairWave`。`fm_*` と FM のエンベロープ・LFO が効く。無音から鳴らすときは位相を 0 から始める）。
    FmPair,
    /// ウェーブテーブル（`TableWave`。`wt`・`wt_pos`・`wt_warp`。使う曲は再生の前に表を作る）。
    Table,
}

/// 声の重ね方（`source/unison.rs` の `Voicing` の実装）。読むパラメータも重ね方で決まる。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::synth::va::engine) enum StackVoicing {
    /// 声の配置を表に覚えておく重ね方（`CachedVoices`）。`voices`・`detune`・`width`・`uni_*` で決める。
    Cached,
    /// 声の配置を毎回求める重ね方（`FixedVoices`）。`fm_uni`・`fm_det`・`fm_drift`・`width` で決める。
    Fixed,
}

/// 重ねた音の広がりの扱い。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::synth::va::engine) enum Breadth {
    /// 特別な扱いをしない。
    Plain,
    /// スーパーソウと同じ扱い：最初の位相を `phase_mode` で選べ、2 つ目の発振器は左右に広い音に合わせて
    /// 小さめに混ぜ、リングモジュレーションは振幅の小さい分を持ち上げる。
    Wide,
}

impl Osc {
    /// 重ねる 1 声の波形（重ねない発振器なら `None`）。
    pub(in crate::synth::va::engine) fn stack_wave(self) -> Option<StackWave> {
        match self {
            Osc::Stack(w, _, _) => Some(w),
            _ => None,
        }
    }

    /// スーパーソウと同じ広がりの扱いをするか（[`Breadth::Wide`]）。
    pub(in crate::synth::va::engine) fn is_wide(self) -> bool {
        matches!(self, Osc::Stack(_, _, Breadth::Wide))
    }

    /// 2 オペレーターの FM の波形を使うか（FM のエンベロープ `fm_env` が効く。無音から鳴らすときは位相を 0 から）。
    pub(in crate::synth::va::engine) fn uses_fm_pair(self) -> bool {
        self.stack_wave() == Some(StackWave::FmPair)
    }

    /// ウェーブテーブルの表を使うか（再生の前に表を作る）。
    pub(in crate::synth::va::engine) fn uses_tables(self) -> bool {
        self.stack_wave() == Some(StackWave::Table)
    }

    /// 声ごとの経過時間で減衰を決めるか（和音の声ごとに鳴らしてからの秒数を渡す）。
    pub(in crate::synth::va::engine) fn per_voice_time(self) -> bool {
        matches!(self, Osc::Fmx | Osc::Add)
    }

    /// 弱い音の柔らかさ（`vel_tone`）を、フィルターではなく音の元で作るか（FM の深さ・加算合成の倍音の傾き）。
    pub(in crate::synth::va::engine) fn softens_at_source(self) -> bool {
        matches!(self, Osc::Fmx | Osc::Add) || self.uses_fm_pair()
    }
}

/// 1 つの音色の定義（[`tones!`] の一覧の 1 行）。
#[derive(Clone, Copy, Debug)]
pub(in crate::synth::va::engine) struct ToneDef {
    /// 分類。
    pub(in crate::synth::va::engine) class: ToneClass,
    /// 旋律の発振器（分類が `Melodic` のときだけ意味を持つ）。
    pub(in crate::synth::va::engine) osc: Osc,
}

/// 知らない番号の定義（翻訳で弾くので曲からは来ない。無音）。
const OTHER: ToneDef = ToneDef {
    class: ToneClass::Other,
    osc: Osc::None,
};

/// 音色の番号から定義を引く。知らない番号は無音の [`ToneClass::Other`]。
#[inline]
pub(in crate::synth::va::engine) fn tone_def(t: u8) -> &'static ToneDef {
    DEFS.get(t as usize).unwrap_or(&OTHER)
}

/// 音色の分類。音を作る道（発振器・物理モデル・ドラムなど）ごとにまとめたもの。
///
/// 何のためにあるか：音色の番号（`@n`）ごとの分岐をエンジンのあちこちに書くと、音色を足すたびに
/// 同じ一覧（「旋律の発振器はどれか」「ドラムはどれか」）を何か所も直すことになる。音色の性質の判定は
/// この分類と [`tone_class`] だけで行い、ほかの部品は分類で振り分ける。
///
/// 約束：番号から分類への対応は 1 か所（[`tones!`] の一覧）だけに書く。分類を足したら、`voice.rs` の
/// 音を作る `match` と [`ToneClass`] のメソッドを見直す。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::synth::va::engine) enum ToneClass {
    /// 発振器で鳴らす旋律の音色（発振器の組み合わせは [`Osc`]）。
    /// 2 つ目の発振器・サブ発振器・和音用の発振器を重ねられる。
    Melodic,
    /// ノイズ（`@4`）。
    Noise,
    /// 物理モデルの弦（`@17`、`waveguide.rs`）。
    String,
    /// ノイズで鳴らす管（`@18`、`tube.rs`）。
    Tube,
    /// リードで鳴らす管と自由リード（`@26`、`reed.rs`）。
    Reed,
    /// サンプラー（`@14`）。
    Sampler,
    /// 合成のドラム（`@5`〜`@11`・`@21`〜`@25`）。
    Drum,
    /// ティンパニ（`@19`）。ドラムと同じく鍵盤で音量のエンベロープを始め直すが、鳴っている膜を叩き足す。
    Timpani,
    /// 知らない番号（翻訳で弾くので曲からは来ない）。無音で、ドラムとしても扱わない。
    Other,
}

impl ToneClass {
    /// ドラムとして鳴らすか（音量のエンベロープを叩くたびに始め、離しても余韻へ移らない。
    /// 2 つ目の発振器・ノイズの層・和音を重ねない）。ティンパニを含む。
    pub(in crate::synth::va::engine) fn is_drum(self) -> bool {
        matches!(self, ToneClass::Drum | ToneClass::Timpani)
    }

    /// 物理モデル（遅延線や共振器を `Physical`（`source/physical.rs`） に持つ）の音色か。
    pub(in crate::synth::va::engine) fn is_physical(self) -> bool {
        matches!(self, ToneClass::String | ToneClass::Tube | ToneClass::Reed)
    }
}

/// 音色の番号から分類を求める（[`ToneClass`]）。
pub(in crate::synth::va::engine) fn tone_class(t: u8) -> ToneClass {
    tone_def(t).class
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_melodic_tone_has_an_oscillator() {
        for (t, d) in DEFS.iter().enumerate() {
            assert_eq!(
                d.class == ToneClass::Melodic,
                d.osc != Osc::None,
                "@{t}: 旋律の音色だけが発振器を持つ"
            );
        }
    }

    #[test]
    fn unknown_tone_is_other() {
        assert_eq!(tone_class(tone::COUNT as u8), ToneClass::Other);
        assert_eq!(tone_class(u8::MAX), ToneClass::Other);
    }
}
