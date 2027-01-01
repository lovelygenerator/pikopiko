//! 小節で書くくり返し：`[ … ]:17`（17 小節目の頭に着くまで）と `[ … ]:+8`（ここから 8 小節分）。
//!
//! 何のためにあるか：長い曲では「区間の終わりまで同じフレーズをくり返す」が多く、回数で書くと区間の長さを
//! フレーズの長さで割る計算が要る。行き先の小節を書けば回数は展開で決まり、ちょうど着くことも確かめられる。
//! `]:17` は曲の構成を全トラックで同じ番号にそろえる所、`]:+8` は何度も使うマクロや 2 回以上通る所で使う。
//!
//! 守っている約束：
//! - 行き先にちょうど着かなければ E0426 にする。途中で切ると、数え違いが音の欠けになって気付けないため。
//! - 着いたあとは、同じ回数で書いた `[ … ]n` とまったく同じイベント列になる。
//! - `]:17` に着いたことは、番号つきの `@bar 17` が合ったのと同じに扱う（前のずれの覚えを消す）。
//! - `]:+8` は小節の頭からだけ始められる（途中から数えると、手前のずれを抱えたまま鳴って気付けないため）。
//!   着いたことは番号なしの `@bar` と同じに扱う：手前で小節まるごと数え違えていても見分けられないので、前の
//!   ずれの覚えは消さない。
//!
//! 1 回分の長さは中の `l` などで回ごとに変わることがあるので、割り算では決めず、1 回ずつ展開して位置を見る。
//! 前提と単位：tick は内部の tick。小節の数え方は `@bar` と同じ（`bars.rs`）。

use super::bars::{bar_and_beat, bar_start};
use super::*;
use crate::compiler::ast::UntilBar;

/// 1 回分を展開する前の状態。行き過ぎたときにその回をなかったことにするため（後ろの小節の確認に、同じ
/// ずれを続けて出さないよう、位置を行き先に合わせ直す）。
struct Checkpoint {
    state: State,
    events: usize,
    glides: usize,
    ramps: usize,
    param_ramps: usize,
    swings: usize,
    layer_sels: usize,
}

impl Expander<'_> {
    fn checkpoint(&self, st: &State) -> Checkpoint {
        Checkpoint {
            state: st.clone(),
            events: self.events.len(),
            glides: self.glides.len(),
            ramps: self.ramps.len(),
            param_ramps: self.param_ramps.len(),
            swings: self.swings.len(),
            layer_sels: self.layer_sels.len(),
        }
    }

    fn rewind(&mut self, c: Checkpoint, st: &mut State) {
        *st = c.state;
        self.events.truncate(c.events);
        self.glides.truncate(c.glides);
        self.ramps.truncate(c.ramps);
        self.param_ramps.truncate(c.param_ramps);
        self.swings.truncate(c.swings);
        self.layer_sels.truncate(c.layer_sels);
    }

    /// `[ body ]:17`・`[ body ]:+8`。`break_at` は `|` の位置で、最後の回はそこで抜ける。
    pub(super) fn loop_until(
        &mut self,
        body: &[Node],
        break_at: Option<usize>,
        until: &UntilBar,
        st: &mut State,
    ) {
        st.last_extendable = Extendable::None;
        let Some(target) = repeat_target(until, st.tick, self.ast.meter) else {
            if until.relative {
                self.starts_mid_bar(until, st);
            } else {
                self.already_there(until, st);
            }
            return;
        };
        self.loop_depth += 1;
        let (head, tail) = body.split_at(break_at.unwrap_or(body.len()));
        let mut count = 0u32;
        loop {
            let before = self.checkpoint(st);
            let from = st.tick;
            self.seq(head, st);
            let part = st.tick - from;
            if self.aborted || st.tick == target {
                break;
            }
            self.seq(tail, st);
            if self.aborted {
                break;
            }
            if st.tick == from || st.tick > target {
                let pass = st.tick - from;
                self.rewind(before, st);
                let track = track_letter(st.track.min(25)).to_string();
                let bar = until.bar;
                let message = match (until.relative, pass == 0, break_at.is_some()) {
                    (false, true, _) => msg!("E0426-empty", track = track, bar = bar),
                    (true, true, _) => msg!("E0426-for-empty", track = track, bars = bar),
                    (false, false, true) => msg!(
                        "E0426-break",
                        track = track,
                        bar = bar,
                        part = rest_text(part)
                    ),
                    (true, false, true) => msg!(
                        "E0426-for-break",
                        track = track,
                        bars = bar,
                        part = rest_text(part)
                    ),
                    (false, false, false) => msg!(
                        "E0426-uneven",
                        track = track,
                        bar = bar,
                        pass = rest_text(pass),
                        count = count,
                        left = rest_text(target - from)
                    ),
                    (true, false, false) => msg!(
                        "E0426-for-uneven",
                        track = track,
                        bars = bar,
                        pass = rest_text(pass),
                        count = count,
                        left = rest_text(target - from)
                    ),
                };
                self.unreachable(until, message, st);
                // 続きのない `&` の誤りは重ねない（この回をやめたために続きがなくなっただけ）
                st.tie_open = None;
                self.flush(st);
                st.tick = target;
                break;
            }
            count += 1;
        }
        self.loop_depth -= 1;
        self.bar_aligned(st.track, true, !until.relative);
    }

    /// `]:+8` を小節の途中から始めた。どこへ合わせるのが正しいか決まらないので、1 回もくり返さず、位置も
    /// そのままにする。手前の `@bar` の警告（W0113）だけが出ているトラックでも、この誤りは出す（誤りが 1 つも
    /// ないまま、ずれた曲が通らないように）。
    fn starts_mid_bar(&mut self, until: &UntilBar, st: &State) {
        let (bar, _) = bar_and_beat(self.ast.meter);
        let (at_bar, at_beat, at_extra) = position_args(st.tick, self.ast.meter);
        let message = msg!(
            "E0426-for-start",
            track = track_letter(st.track.min(25)).to_string(),
            bars = until.bar,
            at_bar = at_bar,
            at_beat = at_beat,
            at_extra = at_extra,
            late = rest_text(st.tick % bar)
        );
        self.unreachable(until, message, st);
        self.lost_bar(st.track);
        self.bar_aligned(st.track, false, true);
    }

    /// `track` が小節の頭に戻る（`]:番号`・番号つきの `@bar` が合う）まで、後ろの E0426 を出さない。
    fn lost_bar(&mut self, track: u8) {
        if !self.bar_memo.overrun.contains(&track) {
            self.bar_memo.overrun.push(track);
        }
    }

    /// 始める前から行き先の小節の頭にいる・過ぎている。1 回もくり返さず、位置はそのままにする
    /// （時間は戻せない）。
    fn already_there(&mut self, until: &UntilBar, st: &State) {
        let past = st.tick > bar_start(until.bar, self.ast.meter);
        let (at_bar, at_beat, at_extra) = position_args(st.tick, self.ast.meter);
        let message = msg!(
            "E0426-past",
            track = track_letter(st.track.min(25)).to_string(),
            bar = until.bar,
            at_bar = at_bar,
            at_beat = at_beat,
            at_extra = at_extra
        );
        self.unreachable(until, message, st);
        if past {
            self.lost_bar(st.track);
        }
        // 過ぎているトラックは、後ろの `@bar` でも同じずれを知らせない
        self.bar_aligned(st.track, !past, true);
    }

    /// E0426 を出す。前の行き先を過ぎたまま小節の頭に戻っていないトラックでは、同じずれなので出さない
    /// （誤りは 1 つ残っているので、ずれた曲は通らない）。
    fn unreachable(&mut self, until: &UntilBar, message: Message, st: &State) {
        if self.bar_memo.overrun.contains(&st.track) {
            return;
        }
        if self.bar_memo.first_report(until.span, st.track) {
            self.diags.push(Diagnostic::error(
                codes::UNREACHABLE_BAR,
                until.span,
                message,
            ));
        }
    }
}
