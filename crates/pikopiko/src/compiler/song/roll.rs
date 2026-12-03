//! ロール `e1:32` / `'d a'1:32,15` の展開（`Node::Roll`）。
//!
//! ロールは文法だけの機能で、ここで「打つ長さの音符を並べたもの」に置き換える。イベント列バイナリと
//! 音源はロールを知らないので、内蔵音源でもマイコンの `Sequencer` でも同じように鳴る。
//!
//! 守っている約束：
//! - 手で並べた書き方（`e1:32` なら `e32` を 32 個、`,目標` なら打つたびに `v` を書いたもの）と
//!   同じイベントになる（`tests/integration/roll.rs`）。そのため 1 打ずつ、ふつうの音符・和音と同じ道
//!   （`Expander::node`）を通し、長さだけを [`Expander::roll_stroke`] で差し替える。
//! - 音長を打つ長さで割り切れないとき・打つ長さのほうが長いときは E0233 を出し、元の音符を
//!   ロールにしないで 1 つ鳴らす（時間の進み方は書いたとおりに保ち、誤りを重ねて出さない）。
//! - ロールの後は `^` も `&` も付けられない（`last_extendable` を `None` にする）。

use super::*;

/// 打つ数がこれを超えたら W0119（打つ長さの書き間違い、たとえば `:%1` を知らせる）。
const MAX_ROLL_STROKES: u64 = 256;

impl<'a> Expander<'a> {
    /// `note`（音符か和音）を `div` の長さで打ち続ける。`target` があれば音量を直線で変える。
    pub(super) fn roll(
        &mut self,
        note: &Node,
        div: &Length,
        target: Option<u8>,
        span: Span,
        st: &mut State,
    ) {
        let len = match note {
            Node::Note { len, .. } | Node::Chord { len, .. } => len,
            // 構文解析は音符と和音にしか `:` を付けない
            _ => return self.node(note, st),
        };
        let total = self.ticks(len, st.len_ticks, span);
        let stroke = self.ticks(div, st.len_ticks, span);
        let count = if stroke == 0 || stroke > total {
            self.diags.push(Diagnostic::error(
                codes::BAD_ROLL,
                span,
                msg!(
                    "E0233-longer",
                    div = notation_ticks(stroke),
                    length = notation_ticks(total)
                ),
            ));
            None
        } else if total % stroke != 0 {
            self.diags.push(Diagnostic::error(
                codes::BAD_ROLL,
                span,
                msg!(
                    "E0233-not-divisible",
                    length = notation_ticks(total),
                    div = notation_ticks(stroke)
                ),
            ));
            None
        } else {
            Some(total / stroke)
        };
        let Some(count) = count else {
            self.node(note, st);
            st.last_extendable = Extendable::None;
            return;
        };
        if count > MAX_ROLL_STROKES {
            self.diags.push(Diagnostic::warning(
                codes::LONG_ROLL,
                span,
                msg!("W0119-many", count = count),
            ));
        }
        let from = st.vol as i64;
        for i in 0..count {
            if self.aborted {
                break;
            }
            if let Some(to) = target {
                st.vol = roll_volume(from, to as i64, i, count);
            }
            self.roll_stroke = Some(stroke);
            self.node(note, st);
            self.roll_stroke = None;
        }
        if let Some(to) = target {
            st.vol = to;
        }
        st.last_extendable = Extendable::None;
    }
}

/// `count` 打のうち `i` 打目（0 から）の音量。1 打目が `from`、最後が `to` の直線を、真ん中は
/// 0 から遠いほうへ丸める（整数だけで計算し、機種で値が変わらないようにする）。1 打だけなら `to`。
fn roll_volume(from: i64, to: i64, i: u64, count: u64) -> u8 {
    if count <= 1 {
        return to as u8;
    }
    let den = (count - 1) as i64;
    let num = (to - from) * i as i64;
    let step = if num >= 0 {
        (2 * num + den) / (2 * den)
    } else {
        -((-2 * num + den) / (2 * den))
    };
    (from + step).clamp(0, 15) as u8
}

#[cfg(test)]
mod tests {
    use super::roll_volume;

    #[test]
    fn volume_goes_from_current_to_target() {
        let v: Vec<u8> = (0..4).map(|i| roll_volume(5, 14, i, 4)).collect();
        assert_eq!(v, [5, 8, 11, 14]);
        let down: Vec<u8> = (0..3).map(|i| roll_volume(12, 6, i, 3)).collect();
        assert_eq!(down, [12, 9, 6]);
        assert_eq!(roll_volume(3, 10, 0, 1), 10);
    }
}
