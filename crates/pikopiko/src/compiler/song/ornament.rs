//! 装飾音（前打音 `(e)d4`・名前つきの装飾 `d4:cut` `d4:tap` `d4.:roll` `d4.:cran` `d4:slide`。`Node::Ornament`）の展開と、
//! 1 つの音の高さを鳴らす共通の部品 [`Expander::sound_key`]。
//!
//! **何のためか**：アイリッシュ・ケルトの笛・パイプ・フィドルは、同じ高さの音を舌で切らず、
//! 別の高さの一瞬の音（カット・タップ）で区切って表情を付ける。手で `e%30&d%450` と書けば同じ音に
//! なるが、長さの引き算を毎回書くのは読みにくく、ロールは 5 つの音になる。ここで「前打音の長さの
//! 短い音と本音符を、切らずにつないだ音符」に置き換える。
//!
//! 守っている約束：
//! - 文法だけの機能で、イベント列バイナリと音源は装飾を知らない（どの音源でも鳴る）。展開した音は、
//!   手で `&` でつないで書いたもの（`(e)d4` なら `e%30&d%450`）と同じイベントになる
//!   （`tests/integration/ornament.rs`）。
//! - 前打音は本音符の頭から時間を取る（拍の頭に前打音が来る。本音符の始まりを前へずらさない）。
//!   前打音の長さは `@grace`（既定は 64 分音符 [`DEFAULT_GRACE_TICKS`]）。
//! - カットは本音符の 2 半音上、タップは 2 半音下。調や楽器で違う高さは前打音 `(…)` で書く。
//! - 装飾のロールは、本音符を 3 つ（3 等分した長さが 2 の累乗の音符になるとき＝付点の音長。
//!   ロング・ロール）か 2 つ（それ以外。ショート・ロール）に分け、ロング・ロールは「本音・カット＋本音・
//!   タップ＋本音」、ショート・ロールは「カット＋本音・タップ＋本音」にする。
//! - クランは、本音符を 4 つに分け（端数は最後の 1 つ）、2〜4 つ目の頭に 7・5・4 半音上のカットを入れる
//!   （低い D なら A・G・F#。パイプの低音は指で区切れないので、続けてカットを入れて区切る）。
//! - スライドは、2 半音下から前打音 2 つ分の長さで本音符の高さへ滑り上がり（ポルタメントと同じイベント）、
//!   残りを本音符でつなぐ。
//! - 前打音の合計が本音符の長さ以上・ロールを分けられないときは E0236 を出し、装飾なしの 1 つの音として
//!   鳴らす（時間の進み方は書いたとおりに保ち、誤りを重ねて出さない）。
//! - 装飾の後は本音符と同じく `^` で伸ばせ、`&` でつなげる（最後の本音符を伸ばす・つなぐ）。

use super::*;

/// カット・タップの本音符からの半音。
const CUT_SEMITONES: i32 = 2;
const TAP_SEMITONES: i32 = -2;

/// クランのカットの本音符からの半音（低い D なら A・G・F#）。
const CRAN_SEMITONES: [i32; 3] = [7, 5, 4];

/// スライドの始まりの本音符からの半音と、滑る長さ（前打音いくつ分か）。
const SLIDE_SEMITONES: i32 = -2;
const SLIDE_GRACES: u64 = 2;

/// 切らずにつないで鳴らす音の並び：1 音ずつの高さ（MIDI の番号。範囲はまだ確かめていない）と長さ（内部の tick）。
type Plan = Vec<(i32, u64)>;

impl<'a> Expander<'a> {
    /// 高さ `key`（MIDI の番号。移調を足した後）の音を `dur` だけ鳴らす。範囲外は E0304 で鳴らさずに
    /// 時間だけ進める。直前に `&` が開いていれば、同じ高さなら伸ばし、違う高さなら切らずに音だけ変える
    /// （レガート）。音符 `Node::Note` と装飾音が共有する。
    pub(super) fn sound_key(&mut self, key: i32, dur: u64, span: Span, st: &mut State) {
        if !(0..=127).contains(&key) {
            self.diags.push(Diagnostic::error(
                codes::KEY_OUT_OF_RANGE,
                span,
                msg!("E0304-range", key = key),
            ));
            self.flush(st);
            st.tick += dur;
            st.last_extendable = Extendable::Note;
            return;
        }
        let key = key as u8;
        self.warn_outside_synth(key, span);
        let tied = st.tie_open.take().is_some();
        match (&mut st.pending, tied) {
            (Some(p), true) if p.key == key => {
                p.seg_len += dur;
            }
            (Some(_), true) => {
                // 違う高さへのタイ：切らずに音だけ変える（レガート）
                let start = st.tick;
                st.pending = Some(Pending::new(start, dur, key, st));
                let vel = st.vol;
                self.push(st, start, EventKind::NoteOn { key, vel }, span);
            }
            _ => {
                self.flush(st);
                let start = st.tick;
                st.pending = Some(Pending::new(start, dur, key, st));
                let vel = st.vol;
                self.push(st, start, EventKind::NoteOn { key, vel }, span);
            }
        }
        st.tick += dur;
        st.last_extendable = Extendable::Note;
    }

    /// 音源の鳴らせる高さ（`key_range`）の外なら W0501 を出す（音は鳴らす）。音符・装飾音・ポルタメント・
    /// 和音が共有する。
    pub(super) fn warn_outside_synth(&mut self, key: u8, span: Span) {
        if key < self.key_range.0 || key > self.key_range.1 {
            self.diags.push(Diagnostic::warning(
                codes::KEY_OUTSIDE_SYNTH,
                span,
                msg!(
                    "W0501-outside",
                    synth = self.spec.name,
                    note = crate::report::info::key_name(key),
                    low = crate::report::info::key_name(self.key_range.0),
                    high = crate::report::info::key_name(self.key_range.1)
                ),
            ));
        }
    }

    /// 装飾音を、前打音と本音符を切らずにつないだ音の並びにして鳴らす。
    pub(super) fn ornament(
        &mut self,
        note: &Node,
        graces: &[ChordNote],
        kind: Option<OrnamentKind>,
        span: Span,
        st: &mut State,
    ) {
        let Node::Note {
            pitch,
            len,
            span: nspan,
        } = note
        else {
            // 構文解析は音符にしか装飾を付けない
            return self.node(note, st);
        };
        let total = self.ticks(len, st.len_ticks, *nspan);
        let main = st.key_of(pitch, 0);
        let g = u64::from(st.grace_ticks);
        let plan = match kind {
            None => {
                let front = graces.iter().map(|n| (st.key_of(&n.pitch, n.octave), g));
                self.front_plan(front.collect(), main, total, span)
            }
            Some(OrnamentKind::Cut) => {
                self.front_plan(vec![(main + CUT_SEMITONES, g)], main, total, span)
            }
            Some(OrnamentKind::Tap) => {
                self.front_plan(vec![(main + TAP_SEMITONES, g)], main, total, span)
            }
            Some(OrnamentKind::Roll) => self.roll_plan(main, total, g, span),
            Some(OrnamentKind::Cran) => self.cran_plan(main, total, g, span),
            Some(OrnamentKind::Slide) => {
                let front = vec![(main + SLIDE_SEMITONES, g * SLIDE_GRACES)];
                self.front_plan(front, main, total, span)
            }
        };
        let Some(plan) = plan else {
            // 誤りのときは装飾なしの 1 つの音として鳴らす
            self.sound_key(main, total, *nspan, st);
            return;
        };
        let slide = kind == Some(OrnamentKind::Slide);
        for (i, (key, dur)) in plan.into_iter().enumerate() {
            if i > 0 {
                st.tie_open = Some(span);
            }
            let start = st.tick;
            self.sound_key(key, dur, *nspan, st);
            if slide && i == 0 && (0..=127).contains(&key) {
                // 下の音から本音符の高さへ、この音の長さで滑る（ポルタメントと同じ。次の本音符は同じ高さで
                // 切らずにつなぐので、滑り終えた高さのまま続く）
                let cents = (-SLIDE_SEMITONES * 100) as i16;
                self.push(st, start, EventKind::Portamento { cents, frames: 0 }, span);
                if !self.aborted {
                    self.glides.push((self.events.len() - 1, start, dur));
                }
            }
        }
    }

    /// 本音符の頭に短い音 `front` を並べ、残りを本音符にする（前打音・カット・タップ・スライド）。
    /// `front` の合計が本音符の長さ以上のときは E0236 で `None`。
    fn front_plan(&mut self, front: Plan, main: i32, total: u64, span: Span) -> Option<Plan> {
        let used = front.iter().map(|&(_, dur)| dur).sum();
        if used >= total {
            self.longer(used, total, span);
            return None;
        }
        let mut plan = front;
        plan.push((main, total - used));
        Some(plan)
    }

    /// 装飾のクランの並び：本音符を 4 つに分け（端数は最後）、2〜4 つ目の頭にカットを入れる。
    /// 前打音が 1 つ分より長いときは E0236 で `None`。
    fn cran_plan(&mut self, main: i32, total: u64, g: u64, span: Span) -> Option<Plan> {
        let part = total / 4;
        if g >= part {
            self.longer(g, part, span);
            return None;
        }
        let mut plan = Vec::with_capacity(7);
        plan.push((main, part));
        for (i, step) in CRAN_SEMITONES.into_iter().enumerate() {
            let len = if i == 2 { total - 3 * part } else { part };
            plan.extend([(main + step, g), (main, len - g)]);
        }
        Some(plan)
    }

    /// 装飾のロールの並び。付点の音長（3 等分した長さが 2 の累乗の音符）はロング・ロール、ほかは
    /// ショート・ロール。分けられない・前打音が 1 つ分より長いときは E0236 で `None`。
    fn roll_plan(&mut self, main: i32, total: u64, g: u64, span: Span) -> Option<Plan> {
        let third = total / 3;
        let long = total % 3 == 0
            && third > 0
            && (u64::from(WHOLE_TICKS) % third == 0)
            && (u64::from(WHOLE_TICKS) / third).is_power_of_two();
        let parts = if long { 3 } else { 2 };
        if total % parts != 0 {
            self.diags.push(Diagnostic::error(
                codes::BAD_ORNAMENT,
                span,
                msg!("E0236-split", length = notation_ticks(total), parts = parts),
            ));
            return None;
        }
        let part = total / parts;
        if g >= part {
            self.longer(g, part, span);
            return None;
        }
        let (cut, tap) = (main + CUT_SEMITONES, main + TAP_SEMITONES);
        let mut plan = Vec::with_capacity(5);
        if long {
            plan.push((main, part));
        }
        plan.extend([(cut, g), (main, part - g), (tap, g), (main, part - g)]);
        Some(plan)
    }

    /// 前打音が本音符（ロールでは分けた 1 つ）の長さ以上のときの E0236。
    fn longer(&mut self, grace: u64, length: u64, span: Span) {
        self.diags.push(Diagnostic::error(
            codes::BAD_ORNAMENT,
            span,
            msg!(
                "E0236-longer",
                grace = notation_ticks(grace),
                length = notation_ticks(length)
            ),
        ));
    }
}
