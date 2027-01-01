//! `@` で始まるコマンドの一覧：名前・省略記法・取る名前の種類・書ける所。
//!
//! 補完（`composer::complete`。行頭とトラック行で出すコマンド、コマンドの後に出す名前の種類、公開の
//! 一覧 `COMMANDS`）・言語サービス（`language`。色付けの字句の区切り・定義へ移動・ホバー）・字句の読み方
//! （`parser::lexer` の、名前で定義を選ぶコマンドか）が、この 1 つの表を引く。`@` コマンドを足したら、
//! ここに 1 行足せば全部にそろって効く（一覧ごとに書いていたころは、足し忘れて補完と色付けが食い違った）。

/// コマンドが取る名前の種類（どの定義を指すか）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NameKind {
    /// 音量エンベロープ（`@env`）。
    Envelope,
    /// ビブラート（`@vib`）。
    Vibrato,
    /// デチューン（`@detune`）。
    Detune,
    /// アルペジオ（`@arp`）。
    Arp,
    /// 音色のエンベロープ（`@duty`）。
    Duty,
    /// 波形メモリの波形（`@wave`）。
    Wave,
    /// ウェーブテーブル（`@wavetable`）。
    Wavetable,
    /// FM 音色（`@fm`）。
    Fm,
    /// マーカー（`@mark`。定義はなく、同じ名前の `@mark` どうしをそろえる）。
    Mark,
    /// ショット（`@shot` の定義。トラックでは `!名前` で鳴らす）。
    Shot,
    /// 層（`@layer` の定義、トラックでは `@layer2`・`@layer3` で選ぶ）。
    Layer,
}

impl NameKind {
    /// トラックで選ぶ効果・音色の定義か（`@env 名前` の形で書き、構文解析が同じ読み方で読むもの）。
    pub(crate) fn is_effect(self) -> bool {
        !matches!(self, NameKind::Mark | NameKind::Shot | NameKind::Layer)
    }
}

/// `@` コマンド 1 つ。
#[derive(Debug, Clone, Copy)]
pub(crate) struct AtCommand {
    /// `@` を除いた名前（正規形）。
    pub(crate) name: &'static str,
    /// 省略記法（`mp`。解除は `<省略記法>of`）。
    pub(crate) short: Option<&'static str>,
    /// 取る名前の種類（名前を取らないコマンドは `None`）。
    pub(crate) names: Option<NameKind>,
    /// 行頭に書いて定義を始めるか（`@env 名前 = …`）。
    pub(crate) defines: bool,
    /// トラック行に書けるか。
    pub(crate) in_track: bool,
}

const fn cmd(
    name: &'static str,
    short: Option<&'static str>,
    names: Option<NameKind>,
    defines: bool,
    in_track: bool,
) -> AtCommand {
    AtCommand {
        name,
        short,
        names,
        defines,
        in_track,
    }
}

/// `@` コマンドの表。並びは補完で出す順（トラック行で書けるもの、定義だけのものの順）。
pub(crate) const AT_COMMANDS: [AtCommand; 16] = {
    use NameKind::*;
    [
        cmd("env", None, Some(Envelope), true, true),
        cmd("vib", Some("mp"), Some(Vibrato), true, true),
        cmd("detune", Some("ep"), Some(Detune), true, true),
        cmd("arp", Some("en"), Some(Arp), true, true),
        cmd("duty", None, Some(Duty), true, true),
        cmd("wave", None, Some(Wave), true, true),
        cmd("wavetable", None, Some(Wavetable), true, true),
        cmd("fm", None, Some(Fm), true, true),
        cmd("mark", None, Some(Mark), false, true),
        cmd("bar", None, None, false, true),
        cmd("swing", None, None, false, true),
        cmd("grace", None, None, false, true),
        cmd("layer2", None, Some(Layer), false, true),
        cmd("layer3", None, Some(Layer), false, true),
        cmd("shot", None, Some(Shot), true, false),
        cmd("layer", None, Some(Layer), true, false),
    ]
};

/// 表の全部のコマンドの名前（表の順）。公開の一覧 `composer::complete::COMMANDS` に使う。
pub(crate) const COMMAND_NAMES: [&str; AT_COMMANDS.len()] = {
    let mut out = [""; AT_COMMANDS.len()];
    let mut i = 0;
    while i < AT_COMMANDS.len() {
        out[i] = AT_COMMANDS[i].name;
        i += 1;
    }
    out
};

/// 名前 `name`（`@` を除く）のコマンド。
pub(crate) fn at_command(name: &str) -> Option<&'static AtCommand> {
    AT_COMMANDS.iter().find(|c| c.name == name)
}

/// 省略記法 `short`（`mp` など）のコマンド。
pub(crate) fn short_command(short: &str) -> Option<&'static AtCommand> {
    AT_COMMANDS.iter().find(|c| c.short == Some(short))
}
