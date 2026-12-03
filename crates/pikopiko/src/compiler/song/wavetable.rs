//! `@wavetable 名前` の展開：定義したウェーブテーブルをスロットに置き、`%wt=9 %wt_slot=スロット` に
//! する。
//!
//! ## なぜこの形か
//!
//! ウェーブテーブルの表は音源を作るときに作る（`render` では作らない）ので、曲で使う表は前もって
//! [`SynthConfig::wavetables`](crate::synth::SynthConfig::wavetables) に並んでいる必要がある。
//! `#wavetable` の WAV と同じ並び（スロット）に `@wavetable` の表も置けば、音源は 1 つの仕組みで
//! 両方を鳴らせ、鳴らし方（`%wt=9 %wt_slot`）も同じになる。
//!
//! ## 約束
//!
//! - スロットは、曲の中で `@wavetable 名前` を**初めて使ったとき**に、`#wavetable` と、それまでに置いた
//!   `@wavetable` の使っていない番号から小さい順に選ぶ。使わない定義（音色集で読み込んだだけのもの）は
//!   スロットもメモリも使わない。空きがなければ E0605。
//! - 波形の名前（`@wave`）はここで引く。ない名前は E0409（`@wave` を使ったときと同じ）。使った
//!   `@wavetable` と、それに並べた `@wave` は「使った」と数える（W0105 を出さない）。
//! - 表のメモリは `#wavetable` の表と合わせて 1 曲の上限（[`WAVETABLE_MEMORY_LIMIT`]）まで。
//! - ウェーブテーブルを持たない音源（パラメータ `wt`・`wt_slot` がない）では何もせず、曲で最初の
//!   1 か所だけ警告する（W0116。`@wave` を波形メモリのない音源で使ったときと同じ扱い）。

use super::*;
use crate::synth::{WavetableAsset, WavetableSource, WAVETABLE_MEMORY_LIMIT, WAVETABLE_SLOTS};

/// 取り込んだ表を鳴らす `%wt` の値（`va` の表の番号。組み込みの 0〜7・`@wave` の 8 の次）。
const IMPORTED_TABLE: u32 = 9;

impl Expander<'_> {
    /// `@wavetable 名前` を、表のスロットを選ぶパラメータのイベントにする。
    pub(super) fn wavetable_select(&mut self, st: &State, name: &str, span: Span) {
        let Some(di) = self.ast.wavetable_defs.iter().position(|d| d.name == name) else {
            let names: Vec<&str> = self
                .ast
                .wavetable_defs
                .iter()
                .map(|d| d.name.as_str())
                .collect();
            // `@wavetable` には解除（`off`）がないので、ほかの定義と違う文にする
            let mut d = Diagnostic::error(
                codes::UNDEFINED_EFFECT,
                span,
                msg!("E0409-undefined-wavetable", name = name),
            );
            if let Some(near) = crate::nearest(name, &names) {
                d = d.with_suggestion(format!("@wavetable {near}"));
            }
            self.diags.push(d);
            return;
        };
        // 使った定義と、それに並べた波形は、置けたかどうかによらず「使った」と数える
        // （ウェーブテーブルのない音源で、使っていないという警告を重ねて出さない）
        self.wavetable_used[di] = true;
        for (wname, _) in &self.ast.wavetable_defs[di].waves {
            if let Some(wi) = self.ast.waves.iter().position(|w| &w.name == wname) {
                self.waves_in_tables[wi] = true;
            }
        }
        let (Some(wt), Some(slot_param)) = (
            self.spec.param_index("wt"),
            self.spec.param_index("wt_slot"),
        ) else {
            if !self.wavetable_warned {
                self.wavetable_warned = true;
                self.diags.push(Diagnostic::warning(
                    codes::WAVE_WITHOUT_MEMORY,
                    span,
                    msg!("W0116-wavetable", synth = self.spec.name),
                ));
            }
            return;
        };
        let slot = match self.wavetable_map[di] {
            Some(s) => s,
            None => match self.place_wavetable(di, span) {
                Some(s) => s,
                None => return,
            },
        };
        let t = st.tick;
        for (id, value) in [(wt, IMPORTED_TABLE), (slot_param, u32::from(slot))] {
            self.push(
                st,
                t,
                EventKind::Param {
                    id: id as u16,
                    value,
                },
                span,
            );
        }
    }

    /// 定義 `di` の表を作ってスロットに置く。置けなければ診断を出して `None`。
    fn place_wavetable(&mut self, di: usize, span: Span) -> Option<u8> {
        let def = &self.ast.wavetable_defs[di];
        if def.waves.is_empty() {
            // 定義の行に誤りがあった（診断は出ている）
            return None;
        }
        let mut waves = Vec::with_capacity(def.waves.len());
        let mut missing = false;
        for (wname, wspan) in &def.waves {
            match self.ast.waves.iter().position(|w| &w.name == wname) {
                Some(wi) => waves.push(self.ast.waves[wi].values),
                None => {
                    missing = true;
                    let names: Vec<&str> = self.ast.waves.iter().map(|w| w.name.as_str()).collect();
                    self.undefined_effect("@wave", "@wave {} = v0 v1 … v31", wname, &names, *wspan);
                }
            }
        }
        if missing {
            return None;
        }
        let taken = |s: u8, ex: &Self| {
            ex.ast.wavetables.iter().any(|a| a.slot == s)
                || ex.wavetable_assets.iter().any(|a| a.slot == s)
        };
        let Some(slot) = (0..WAVETABLE_SLOTS).find(|&s| !taken(s, self)) else {
            self.diags.push(Diagnostic::error(
                codes::BAD_WAVETABLE,
                span,
                msg!(
                    "E0605-slots",
                    name = def.name.clone(),
                    max = WAVETABLE_SLOTS
                ),
            ));
            return None;
        };
        let asset = WavetableAsset {
            slot,
            source: WavetableSource::Waves {
                name: def.name.clone(),
                waves,
                lofi: def.lofi,
            },
            norm: true,
            span,
        };
        if let Some(check) = self.spec.check_wavetable {
            match check(&asset) {
                Ok(bytes) if self.wavetable_bytes + bytes > WAVETABLE_MEMORY_LIMIT => {
                    self.diags.push(Diagnostic::error(
                        codes::BAD_WAVETABLE,
                        span,
                        msg!(
                            "E0605-memory",
                            path = asset.label(),
                            max = WAVETABLE_MEMORY_LIMIT >> 20
                        ),
                    ));
                    return None;
                }
                Ok(bytes) => self.wavetable_bytes += bytes,
                Err(m) => {
                    self.diags
                        .push(Diagnostic::error(codes::BAD_WAVETABLE, span, m));
                    return None;
                }
            }
        }
        self.wavetable_assets.push(asset);
        self.wavetable_map[di] = Some(slot);
        Some(slot)
    }
}
