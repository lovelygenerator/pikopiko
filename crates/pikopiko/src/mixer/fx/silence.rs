//! 無音が続いたときにフィルターの状態を 0 にする見張り（[`SilenceGate`]）。

/// 入力が 1 秒続けて聞こえないほど小さい（絶対値 1e-20 未満）あいだの見張り。
///
/// フィードバックのあるフィルター（ヒルベルト変換のオールパス・ハイパス）は、入力が 0 になっても
/// 状態が厳密な 0 にならず、非正規化数（約 1e-45）の底で止まる。CPU によっては非正規化数の演算が
/// 桁違いに遅く、無音のあいだも毎サンプル重いままになる（`tests/va/silence.rs`）。そこで、無音が
/// 1 秒続いたら状態を 0 にして（このとき状態はとうに −400 dB 以下で、音は変わらない）、
/// 次の音が来るまで処理を飛ばして入力をそのまま返す。
#[derive(Default)]
pub(crate) struct SilenceGate {
    quiet: u32,
}

/// [`SilenceGate::tick`] の答え。
pub(crate) enum Quiet {
    /// 普通に処理する。
    Run,
    /// 無音が続いた：状態を 0 にして、この 1 サンプルは入力を返す。
    Flush,
    /// 状態を 0 にしたあと：処理を飛ばして入力を返す。
    Skip,
}

impl SilenceGate {
    /// 聞こえないとみなす絶対値。
    const SILENT: f32 = 1e-20;

    pub(crate) fn tick(&mut self, x: [f32; 2], sample_rate: f32) -> Quiet {
        if x[0].abs() >= Self::SILENT || x[1].abs() >= Self::SILENT {
            self.quiet = 0;
            return Quiet::Run;
        }
        let limit = sample_rate.max(1.0) as u32;
        if self.quiet < limit {
            self.quiet += 1;
            if self.quiet == limit {
                return Quiet::Flush;
            }
            return Quiet::Run;
        }
        Quiet::Skip
    }

    pub(crate) fn reset(&mut self) {
        self.quiet = 0;
    }
}
