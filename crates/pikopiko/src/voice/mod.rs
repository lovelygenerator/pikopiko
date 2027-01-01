//! A synthesized singing voice (`voice` feature) built only from common phonetic values.
//!
//! 合成の声（機能 `voice`）。音素の列を、音声学の一般的な値だけで作った「架空の歌い手」に歌わせる。
//!
//! 何のためにあるか：ボコーダー（機能 `vocoder`）のモジュレーターや、サンプラーの素材に使う「人の声に近い音」を、
//! 録音なしで作るため。特定の人の録音を使わないので、素材の権利の心配がなく、実在の声に似せることもない。
//!
//! ```
//! use pikopiko::voice::{self, VoiceParams};
//!
//! let params = VoiceParams::parse("pitch=350 tract=1.36 oq=0.85 breath=0.07").unwrap();
//! let song = voice::parse_syllables("ka:60:0.5 e:62:0.5 ru:64:0.5").unwrap();
//! let wave = voice::render(&song, &params, 44_100).unwrap();
//! assert!(wave.len() > 44_100);
//! ```
//!
//! # 部品
//!
//! - [`VoiceParams`]：歌い手の値（声の高さ・声道の長さ・声帯の柔らかさ・息・明るさ・揺れ・子音の強さ）。
//!   `key=value` を空白で並べたテキストで読み書きする（[`VoiceParams::parse`]・[`VoiceParams::to_text`]）。
//!   テキストを正本にするのは、エディタなどの使う側が状態を持たずに済み、そのまま保存・比較できるため。
//!   [`PRESETS`]・[`VoiceParams::preset`] は組み込みの声（`plain`＝既定の男声、`sweet`＝甘く柔らかな女の子の声、
//!   `genki`＝元気な掛け声の女の子の声）。
//! - [`Character`]：感覚の言葉のつまみ（高さ・大人↔子ども・甘さ・息っぽさ・元気さ、どれも 0〜100）。
//!   [`Character::to_params`] で [`VoiceParams`] に換算する。内部の値を直接触らずに好みの声へ寄せるためにある。
//!   [`Character::variant`] は「どちらが好き？」で選んでいくための、近くの候補を決まった乱数で作る。
//! - [`Syllable`]・[`parse_syllables`]：音素の列（`ka:60:0.5` のように「子音＋母音:ノート番号:秒」。
//!   音節の中で高さを動かすときは `ku:59>62:0.24`。拗音 `kya`、撥音 `n`、促音は母音の後の `q`）。
//!   [`PHRASES`]・[`phrase`] は試聴用の組み込みの歌。
//! - [`render`]：歌わせて、モノラルの `f32` の列を返す。
//!
//! # 方式（素朴な「鋸歯状波＋並列の共振器」より声らしくなる要素を、効きの大きい順に入れた）
//!
//! - 声帯の波形：Rosenberg のパルスの微分（唇からの放射を含めた形）を 1 周期の表にして倍音に分け、
//!   声の高さに合わせて 10kHz（またはナイキストの手前）までの倍音を足し合わせる。折り返しの雑音が出ない。
//! - 声道：第 1〜第 5 フォルマントの共振器を縦につなぐ（実際の声道と同じ形）。母音の間は約 70ms、
//!   子音の中では約 25ms かけて値を滑らせる（前後の音素の影響）。
//! - 揺れ：周期ごとの音程の揺れ（jitter）と音量の揺れ（shimmer）、遅れて始まるビブラート、音の頭のしゃくり。
//! - 息：声帯が開いている間に強く出るノイズを声帯の音に混ぜる。
//! - 明るさ：声道の後に 1 次の高域の持ち上げ。Rosenberg のパルスは閉じ方がなめらかで、そのままでは
//!   実際の声より 2〜5kHz が暗いため、普通の声の明るさに寄せる。
//! - 子音：k・t・p（閉鎖 → 破裂 → 気息）、g・d・b（短い閉鎖と弱い破裂）、r（はじき音）、n・m（鼻音）、
//!   s・sh・h・f（摩擦）、ch・ts（閉鎖の後に摩擦が続く破擦音）、z・j（短い閉鎖の後、声を出したままの摩擦）、
//!   y・w（「い」「う」の口の形から母音へ滑る接近音）。拗音は子音の後に「い」の口の形を約 40ms 通る。
//! - 撥音「ん」：次の音節の口の形に合わせて m・n・ŋ の鼻音か、鼻にかかった母音を伸ばす。
//! - 促音「っ」：前の音節の終わりを閉鎖にして声を止め、次の子音を拍の頭で破裂させる。
//!
//! 表現のつまみ（どれも既定 0 で、0 なら上の方式のまま。参考の声に寄せる試作で効いたものだけを残した）：
//!
//! - 抑揚 `smooth`：音程を 2 次の追従（行き過ぎて戻る）で動かし、つながる音節の区切りで音量を落とさない。
//! - 揺らぎ `drift`：ゆっくりした音程の揺らぎと、ビブラートの速さ・深さの揺れ（別の乱数）。
//! - 音量の山 `swell`：母音の入りを柔らかく膨らませ、後半で少し落とし、高い音ほど少し強くする。
//! - 高い音域の補正 `high`：声の高さに合わせて口の共鳴の幅を広げ、第 1 フォルマントを声の高さより少し上に
//!   保つ。高い声で倍音が共鳴の山に重なるかどうかで母音ごとの大きさがばらつくのを抑える。
//! - 響き：明瞭さ `presence`（3kHz 付近）、歌い手の響き `ring`（4kHz 付近の狭い山）、
//!   高域の空気感 `air`（第 6・第 7 フォルマントと 5kHz より上の棚）。
//!
//! 値（母音のフォルマントなど）は日本語の成人男性の平均を土台にし、`tract` を掛けて女性・子どもの声道にする。
//!
//! # 約束
//!
//! - 同じ入力からは、同じ音になる（乱数はシードを固定）。
//! - 他のモジュールに依存しない（`&[f32]` を返すだけ）。
//! - MML の文法（歌詞の書き方）はまだ決めていない。決めたらこのモジュールの [`Syllable`] を使う。

mod character;
mod params;
mod phoneme;
mod synth;

pub use character::Character;
pub use params::{ParamInfo, VoiceParams, PARAMS, PRESETS};
pub use phoneme::{parse_syllables, phrase, Consonant, Nasal, Syllable, Vowel, PHRASES};
pub use synth::render;
pub(crate) use synth::{closure_secs, harmonics, sokuon_closure_at, Frame, Singer};

use std::fmt;

/// 合成の声の誤り。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum VoiceError {
    /// 値（名前）が範囲の外。
    OutOfRange(&'static str),
    /// 知らない値の名前（`key=value` の `key`）。
    UnknownKey(String),
    /// 値が読めない（`key=value` の形でない、数でない）。
    BadValue(String),
    /// 音節が読めない（`ka:60:0.5` の形でない、知らない子音・母音）。
    BadSyllable(String),
    /// 歌う音節がない。
    Empty,
    /// サンプルレートが低すぎる（8000Hz 未満）。
    SampleRate(u32),
}

impl crate::text::Localized for VoiceError {
    fn text_key(&self) -> &'static str {
        match self {
            VoiceError::OutOfRange(_) => "err-voice-out-of-range",
            VoiceError::UnknownKey(_) => "err-voice-unknown-key",
            VoiceError::BadValue(_) => "err-voice-bad-value",
            VoiceError::BadSyllable(_) => "err-voice-bad-syllable",
            VoiceError::Empty => "err-voice-empty",
            VoiceError::SampleRate(_) => "err-voice-sample-rate",
        }
    }

    fn text_args(&self, f: &mut dyn FnMut(&'static str, crate::text::TextArg<'_>)) {
        use crate::text::TextArg::{Int, Str};
        match self {
            VoiceError::OutOfRange(name) => f("name", Str(name)),
            VoiceError::UnknownKey(t) | VoiceError::BadValue(t) | VoiceError::BadSyllable(t) => {
                f("text", Str(t))
            }
            VoiceError::Empty => {}
            VoiceError::SampleRate(r) => f("rate", Int(i64::from(*r))),
        }
    }

    fn catalogs(&self) -> &'static [crate::text::Catalog] {
        crate::text_table::CATALOGS
    }
}

impl fmt::Display for VoiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        crate::text::write_localized(f, self, crate::text::DEFAULT_LANG)
    }
}

impl std::error::Error for VoiceError {}
