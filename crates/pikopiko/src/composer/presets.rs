//! 定番の音量エンベロープ・ビブラート・デチューン・アルペジオの定義（作曲支援）。
//!
//! エディタの挿入のメニューや、生成AIへの案内に使える。どれも `docs/spec.md` の文法どおりの
//! 定義の行で、そのまま曲の先頭に書ける。すべてのプリセットが誤りも警告も出さないことを
//! テストで確かめている（`tests/integration/edit.rs`）。

/// プリセットの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
#[non_exhaustive]
pub enum PresetKind {
    /// 音量エンベロープ（`@env`）。
    Env,
    /// ビブラート（`@vib`）。
    Vib,
    /// デチューン（`@detune`）。
    Detune,
    /// アルペジオ（`@arp`）。
    Arp,
}

impl PresetKind {
    /// 定義と選択に使うコマンド（`@env` など）。
    pub const fn command(self) -> &'static str {
        match self {
            PresetKind::Env => "@env",
            PresetKind::Vib => "@vib",
            PresetKind::Detune => "@detune",
            PresetKind::Arp => "@arp",
        }
    }
}

/// 1つのプリセット。`name` は定義の名前で、画面の表示名は利用側で `name` から引く。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Preset {
    pub kind: PresetKind,
    /// 定義の名前（英小文字と数字）。同じ種類の中で重ならない。
    pub name: &'static str,
    /// `=` の後ろ（値の並び）。
    pub body: &'static str,
}

impl Preset {
    /// 曲の先頭に書く定義の行（`@env pluck = 15 12 9 6 3 0`）。
    pub fn definition(&self) -> String {
        format!("{} {} = {}", self.kind.command(), self.name, self.body)
    }

    /// トラックの中で選ぶ書き方（`@env pluck`）。
    pub fn select(&self) -> String {
        format!("{} {}", self.kind.command(), self.name)
    }
}

const fn p(kind: PresetKind, name: &'static str, body: &'static str) -> Preset {
    Preset { kind, name, body }
}

/// 内蔵のプリセット（種類ごとに、よく使う順）。
pub const PRESETS: &[Preset] = &[
    // 音量エンベロープ
    p(PresetKind::Env, "pluck", "15 13 11 9 7 5 4 3 2 1 0"),
    p(PresetKind::Env, "piano", "15 14 13 12 * 11:4 / 8:2 5:2 2:2"),
    p(PresetKind::Env, "organ", "15 / 12 6"),
    p(
        PresetKind::Env,
        "pad",
        "3 6 9 12 15 * 14:6 13:6 14:6 / 10:4 6:4 3:4",
    ),
    p(
        PresetKind::Env,
        "bell",
        "15 12 10 9:2 8:3 7:4 6:6 5:8 4:10 3:12",
    ),
    p(PresetKind::Env, "swell", "2:3 4:3 6:3 8:3 10:3 12:3 15"),
    p(PresetKind::Env, "echo", "15 10 6 3 0:4 8 5 3 1 0:4 4 2 1 0"),
    // ビブラート
    p(PresetKind::Vib, "light", "20 55 15"),
    p(PresetKind::Vib, "wide", "12 50 40"),
    p(PresetKind::Vib, "fast", "0 80 20"),
    // デチューン
    p(PresetKind::Detune, "chorus", "8"),
    p(PresetKind::Detune, "bend", "-100:2 -60:2 -30:2 -10:2 0"),
    p(
        PresetKind::Detune,
        "drop",
        "0:6 / -50:2 -150:2 -300:2 -600:2",
    ),
    // アルペジオ（半音。1 段 2 フレームで繰り返す）
    p(PresetKind::Arp, "major", "* 0:2 4:2 7:2"),
    p(PresetKind::Arp, "minor", "* 0:2 3:2 7:2"),
    p(PresetKind::Arp, "octave", "* 0:2 12:2"),
    p(PresetKind::Arp, "kick", "12 7 3 0"),
];

/// 種類ごとのプリセット。
pub fn of_kind(kind: PresetKind) -> impl Iterator<Item = &'static Preset> {
    PRESETS.iter().filter(move |p| p.kind == kind)
}

/// 種類と名前でプリセットを探す。
pub fn find(kind: PresetKind, name: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.kind == kind && p.name == name)
}
