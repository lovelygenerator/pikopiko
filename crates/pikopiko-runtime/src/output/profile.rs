//! よく使う出力の補正の設定（バンドの並び）。[`super::EqSettings::new`] に渡して使う。
//!
//! 曲（MML）は変えずに、鳴らす機器に合わせて音の帯域を整える。値は出発点で、
//! 機器や好みに合わせて変えてよい（自分でバンドを並べてもよい）。

use super::band::Band;

/// ファミコン（NES）の本体の出力回路を模した帯域。
///
/// 本体の音声出力は、2 つの 1 次のハイパス（約 90Hz と約 440Hz）と 1 次のローパス（約 14kHz）を
/// 通る形で知られている。矩形波の低音が細く、高い倍音が少し丸い、実機らしい鳴り方に近づく。
pub const FAMICOM: &[Band] = &[
    Band::LowCut1 { hz: 90.0 },
    Band::LowCut1 { hz: 440.0 },
    Band::HighCut1 { hz: 14_000.0 },
];

/// スマートフォン・携帯ゲーム機などの小さいスピーカー向け。
///
/// 小さいスピーカーでは鳴らない 150Hz より下を削る。鳴らない低音に音量の余裕を使わずに済み、
/// 音量を上げたときの割れやびりつきが減る。
pub const SMALL_SPEAKER: &[Band] = &[Band::LowCut {
    hz: 150.0,
    q: 0.707,
}];

/// 聞こえない超低音（30Hz より下）だけを削る。どの機器でも音はほとんど変わらず、
/// 直流のずれや超低音がリミッター・音量の余裕を食うのを防ぐ。
pub const SUBSONIC: &[Band] = &[Band::LowCut { hz: 30.0, q: 0.707 }];

/// 名前つきの補正の一覧（名前, バンドの並び）。コマンドラインや AI のツールのように、
/// 文字で補正を選ぶ使う側のための表。名前は英小文字とハイフンで、変えない約束。
pub const NAMED: &[(&str, &[Band])] = &[
    ("famicom", FAMICOM),
    ("small-speaker", SMALL_SPEAKER),
    ("subsonic", SUBSONIC),
];

/// 名前から補正を引く（[`NAMED`]）。知らない名前なら `None`。
pub fn by_name(name: &str) -> Option<&'static [Band]> {
    NAMED.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}
