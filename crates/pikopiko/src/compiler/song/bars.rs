//! 小節の位置の確認：`@bar`（小節の頭の確認、W0113）と、トラックをまたぐ同じ名前の `@mark`（E0418）。
//!
//! 何のためにあるか：MML は 1 拍の数え違いがあっても誤りにならず、そのトラックだけがずれたまま鳴る。
//! 長い曲を手で書くときや AI に書かせるときに、このずれを `check` で見つけるため。
//! - `@bar 9` は「ここが 9 小節目の頭」、`@bar` は「ここがどこかの小節の頭」と書き手が宣言し、
//!   展開した位置と合わなければ、どれだけずれているかを警告にする（音は変えない）。
//! - 同じ名前の `@mark` を複数のトラックに置くと、区間の頭がそろっているかを確かめられる。
//!   位置が違えばマーカーがどこを指すか決まらないので誤りにする。
//!
//! 1 か所ずれると、その後の区間の頭（`@bar 25`・`@bar 41` …、同じ名前の `@mark`）もずれ続ける
//! （フレーズが短ければ、使うたびにずれが積み重なる）。最初の 1 つを直せば全部消えるので、ずれたトラックは
//! 小節の頭に戻るまで `@bar` の警告を出さず、E0418 はトラックごとに最初の 1 つだけを出す（[`BarMemo`]。
//! 読む量を減らし、AI に直させるときに迷わせない）。
//!
//! 前提と単位：tick は内部の tick（全音符 = [`WHOLE_TICKS`]）。小節は曲の頭から 1 で数え、長さは `#meter`
//! （既定 4/4）で決まる。拍子は曲の途中で変えられない。ずれの量は休符の書き方（`r4` など。W0107 の
//! 案内と同じ [`rest_text`]）で示し、足りない・長いのどちらかを書き手が直せるようにする。

use super::*;
use crate::compiler::ast::UntilBar;

/// トラックごとの、ずれを知らせたかどうか（同じ原因のずれを続けて出さないため）。
/// - `drifting`：`@bar` でずれたトラック。小節の頭に戻る（合っている `@bar` を通る）まで、そのトラックの
///   `@bar` の警告は出さない（前のずれを引きずっているだけなので）。戻ったと分かるのは番号つきの
///   `@bar` が合ったとき（番号なしは小節まるごとのずれを見分けられない）。
/// - `marker`：E0418 を出したトラック。マーカーのずれはトラックごとに最初の 1 つだけ出す
///   （誤りなので 1 つは必ず残り、ずれた曲は通らない）。
/// - `reported`：W0113・E0426 を出した (`@bar`・`]:17`・`]:+8` の位置, トラック)。ループ・マクロで同じ所を何度も通っても、
///   トラックごとに 1 回だけ出す（マクロの中の分は、使ったトラックごとに別に知らせる）。
/// - `overrun`：`]:17` の行き先を過ぎていたか、`]:+8` を小節の途中から始めて E0426 を出したトラック。`]:番号` か
///   番号つきの `@bar` で小節の頭に戻るまで、後の `]:番号`・`]:+n` の誤りを出さない（誤りなので 1 つは必ず残る）。
#[derive(Default)]
pub(crate) struct BarMemo {
    drifting: Vec<u8>,
    marker: Vec<u8>,
    reported: Vec<(Span, u8)>,
    pub(super) overrun: Vec<u8>,
}

impl BarMemo {
    /// (`span`, `track`) を初めて知らせるなら覚えて `true`。
    pub(super) fn first_report(&mut self, span: Span, track: u8) -> bool {
        let new = !self.reported.contains(&(span, track));
        if new {
            self.reported.push((span, track));
        }
        new
    }
}

/// `bar` 小節目（1 から）の頭の tick。
pub(crate) fn bar_start(bar: u32, meter: Option<(u8, u8)>) -> u64 {
    u64::from(bar.saturating_sub(1)) * bar_and_beat(meter).0
}

/// 位置 `tick` から始めるくり返しの行き先（`]:17` は 17 小節目の頭、`]:+8` は 8 小節先）の tick。
/// 始められないとき（`]:17` にもう着いているか過ぎている、`]:+8` を小節の途中から始めた）は `None`。
/// 展開と、位置だけの数え上げ（`composer::edit`）が同じ決まりで数えるための関数。
pub(crate) fn repeat_target(until: &UntilBar, tick: u64, meter: Option<(u8, u8)>) -> Option<u64> {
    if until.relative {
        let (bar, _) = bar_and_beat(meter);
        return (tick % bar == 0).then(|| tick + u64::from(until.bar) * bar);
    }
    let target = bar_start(until.bar, meter);
    (tick < target).then_some(target)
}

/// 拍子から 1 小節と 1 拍の長さ（tick）を返す。
pub(super) fn bar_and_beat(meter: Option<(u8, u8)>) -> (u64, u64) {
    let (num, den) = meter.unwrap_or((4, 4));
    let beat = WHOLE_TICKS as u64 / den as u64;
    (beat * num as u64, beat)
}

/// 位置を「9 小節目 2 拍目」の形の文にする（拍の途中なら ` + r16` のように拍の頭からの残りを足す）。
/// 言語ごとの言い回しは診断の文（`.ftl`）に任せ、ここでは番号と記号だけを作る。
pub(super) fn position_args(tick: u64, meter: Option<(u8, u8)>) -> (u64, u64, String) {
    let (bar, beat) = bar_and_beat(meter);
    let in_bar = tick % bar;
    let extra = in_bar % beat;
    let extra_text = if extra == 0 {
        String::new()
    } else {
        format!(" + `{}`", rest_text(extra))
    };
    (tick / bar + 1, in_bar / beat + 1, extra_text)
}

impl<'a> Expander<'a> {
    /// `@bar` / `@bar n` を確かめる。ずれていれば W0113。同じ `@bar` を何度も通る（ループ・マクロ）ときは、
    /// トラックごとに最初にずれた 1 回だけを出す（同じ書き間違いを並べない）。前のずれを引きずっている
    /// トラックでも出さない（[`BarMemo`]）。文にはトラックの名前を入れる（マクロの中の `@bar` は、位置が
    /// マクロの定義を指すので、どのトラックで使ったときにずれたかが分からないため）。
    pub(super) fn check_bar(&mut self, want: Option<u32>, track: u8, tick: u64, span: Span) {
        let meter = self.ast.meter;
        let (at_bar, at_beat, at_extra) = position_args(tick, meter);
        // トラックの番号はチャンネル（名前の `A` = 0）
        let name = track_letter(track.min(25)).to_string();
        let diag = match want {
            Some(n) => {
                let target = bar_start(n, meter);
                if self.bar_aligned(track, tick == target, true) {
                    return;
                }
                let (key, diff) = if tick < target {
                    ("W0113-early", target - tick)
                } else {
                    ("W0113-late", tick - target)
                };
                let message = if key == "W0113-early" {
                    msg!(
                        "W0113-early",
                        bar = n,
                        rest = rest_text(diff),
                        at_bar = at_bar,
                        at_beat = at_beat,
                        at_extra = at_extra,
                        track = name
                    )
                } else {
                    msg!(
                        "W0113-late",
                        bar = n,
                        rest = rest_text(diff),
                        at_bar = at_bar,
                        at_beat = at_beat,
                        at_extra = at_extra,
                        track = name
                    )
                };
                Diagnostic::warning(codes::NOT_AT_BAR, span, message)
            }
            None => {
                let (bar, _) = bar_and_beat(meter);
                let past = tick % bar;
                if self.bar_aligned(track, past == 0, false) {
                    return;
                }
                Diagnostic::warning(
                    codes::NOT_AT_BAR,
                    span,
                    msg!(
                        "W0113-free",
                        long = rest_text(past),
                        short = rest_text(bar - past),
                        at_bar = at_bar,
                        at_beat = at_beat,
                        at_extra = at_extra,
                        track = name
                    ),
                )
            }
        };
        if self.bar_memo.first_report(span, track) {
            self.diags.push(diag);
        }
    }

    /// `@bar` の確認の結果を覚える。合っていれば `true`（番号つきの `@bar` が合ったときだけ、ずれの覚えを
    /// 消す。番号なしの `@bar` は小節まるごとのずれを見分けられないので、合っていても消さない）。
    /// ずれていて、すでにずれを知らせたトラックなら `true`（知らせない）。初めてずれたら覚えて `false`。
    pub(super) fn bar_aligned(&mut self, track: u8, aligned: bool, numbered: bool) -> bool {
        let drifting = &mut self.bar_memo.drifting;
        if aligned {
            if numbered {
                drifting.retain(|&t| t != track);
                self.bar_memo.overrun.retain(|&t| t != track);
            }
            return true;
        }
        if drifting.contains(&track) {
            return true;
        }
        drifting.push(track);
        false
    }

    /// `@mark 名前` を記録する。同じトラックに同じ名前があれば E0413、別のトラックで位置が違えば E0418。
    /// 別のトラックで同じ位置なら、区間の頭がそろっている印として受け入れ、マーカーは 1 つのままにする。
    pub(super) fn record_marker(&mut self, name: &str, track: u8, tick: u64, span: Span) {
        let Some(&(_, prev_tick, prev_span, prev_track)) =
            self.markers.iter().find(|(n, _, _, _)| n == name)
        else {
            self.markers.push((name.to_string(), tick, span, track));
            return;
        };
        if prev_track == track {
            self.diags.push(Diagnostic::error(
                codes::DUPLICATE_MARKER,
                span,
                msg!("E0413-duplicate", name = name, line = prev_span.line),
            ));
            return;
        }
        if prev_tick == tick {
            return;
        }
        // トラックごとに最初の 1 つだけ（後の区間は前のずれを引きずっているだけのことが多い）
        if self.bar_memo.marker.contains(&track) {
            return;
        }
        self.bar_memo.marker.push(track);
        let meter = self.ast.meter;
        let (here_bar, here_beat, here_extra) = position_args(tick, meter);
        let (there_bar, there_beat, there_extra) = position_args(prev_tick, meter);
        let diff = tick.abs_diff(prev_tick);
        // トラックの番号はチャンネル（名前の `A` = 0）
        let track_name = |i: u8| track_letter(i.min(25)).to_string();
        let (here, there) = (track_name(track), track_name(prev_track));
        self.diags.push(Diagnostic::error(
            codes::MARKER_MISALIGNED,
            span,
            msg!(
                "E0418-misaligned",
                name = name,
                track = here,
                at_bar = here_bar,
                at_beat = here_beat,
                at_extra = here_extra,
                other = there,
                line = prev_span.line,
                other_bar = there_bar,
                other_beat = there_beat,
                other_extra = there_extra,
                rest = rest_text(diff)
            ),
        ));
    }
}
