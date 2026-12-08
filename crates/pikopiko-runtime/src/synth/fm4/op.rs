//! `fm4` の 1 つのオペレーター：位相・エンベロープ・波形（対数のサイン波）。
//!
//! 何のためにあるか：FM 音源の音の最小の部品。位相を進め、エンベロープで大きさを決め、前のオペレーターの
//! 出力で位相をずらして（変調して）サイン波を出す。
//!
//! 約束：
//! - 整数だけで計算する（表は [`super::tables`]）。同じ入力なら、どの機種でも同じ値を出す。
//! - 大きさは減衰量（10 ビット、0 = 最大、1023 = 無音）で持つ。1 単位は約 0.094dB（1/64 オクターブ）。
//!   TL は 1 単位 0.75dB（減衰量 8 単位）。
//! - エンベロープはアタック・ディケイ・サステイン・リリースの 4 段で、レート（0〜63）の表で進む
//!   （FM 音源の一般的な形。SSG-EG は持たない）。

use super::tables::{EG_STEPS, EXP, LOG_SIN};

/// 1 つのオペレーターの値の数（[`crate::PATCH_OP_FIELDS`] の長さ）。
pub(super) const FIELDS: usize = crate::PATCH_OP_FIELDS.len();

/// 減衰量の最大（無音）。
pub(super) const ATT_MAX: u16 = 1023;

/// オペレーターの出力の最大の大きさ（符号つき 14 ビットに収まる）。
pub(super) const OUT_MAX: i32 = 8191;

/// エンベロープの段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    Attack,
    Decay,
    Sustain,
    Release,
    Off,
}

/// 1 つのオペレーターの音色の値（[`super::Patch`] の 1 行。範囲は FM 音源の一般的な値と同じ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpParams {
    /// アタックのレート（0〜31。0 は鳴らない、31 はすぐ最大）。
    pub ar: u8,
    /// ディケイのレート（0〜31）。
    pub dr: u8,
    /// サステインの間に下がるレート（0〜31。0 は下がらない）。
    pub sr: u8,
    /// リリースのレート（0〜15）。
    pub rr: u8,
    /// ディケイが終わる大きさ（0〜15。1 段 3dB、15 は 93dB）。
    pub sl: u8,
    /// 全体の減衰（0〜127。1 段 0.75dB）。
    pub tl: u8,
    /// キースケール（0〜3）：高い音ほどエンベロープを速くする度合い。
    pub ks: u8,
    /// 周波数の倍率（0〜15。0 は 0.5 倍）。
    pub ml: u8,
    /// デチューン（0〜7。1〜3 は上へ、5〜7 は下へ少しずらす。4 は 0 と同じ）。
    pub dt: u8,
    /// LFO の音量の揺れを受けるか（0・1。深さはチャンネルの `%ams`）。
    pub am: u8,
}

impl OpParams {
    /// すべて 0 の値（鳴らないオペレーターの初期値）。
    pub(super) const ZERO: Self = Self::from_array([0; FIELDS]);

    /// 並び（[`crate::PATCH_OP_FIELDS`] の順）の 10 個の値から作る。範囲には収めない。
    ///
    /// 項目と並びの対応はここと [`Self::to_array`] の 2 か所だけに書く（名前と上限は表の側）。
    pub(super) const fn from_array(v: [u8; FIELDS]) -> Self {
        Self {
            ar: v[0],
            dr: v[1],
            sr: v[2],
            rr: v[3],
            sl: v[4],
            tl: v[5],
            ks: v[6],
            ml: v[7],
            dt: v[8],
            am: v[9],
        }
    }

    /// 並び（[`crate::PATCH_OP_FIELDS`] の順）の 10 個の値にする。
    pub(super) const fn to_array(self) -> [u8; FIELDS] {
        [
            self.ar, self.dr, self.sr, self.rr, self.sl, self.tl, self.ks, self.ml, self.dt,
            self.am,
        ]
    }

    /// 値を範囲（[`crate::PATCH_OP_FIELDS`] の上限）に収める（バイト列などから読んだ値を、そのまま
    /// 使えるように）。
    pub fn clamped(self) -> Self {
        let mut v = self.to_array();
        for (x, (_, max)) in v.iter_mut().zip(crate::PATCH_OP_FIELDS) {
            *x = (*x).min(max);
        }
        Self::from_array(v)
    }
}

/// 鳴っている 1 つのオペレーターの状態。
#[derive(Debug, Clone, Copy)]
pub(super) struct Operator {
    pub(super) p: OpParams,
    /// 位相（32 ビットで 1 周期。上の 10 ビットが波形の位置）。
    pub(super) phase: u32,
    /// 1 出力サンプルあたりの位相の増分。
    pub(super) inc: u32,
    /// エンベロープの減衰量（0〜1023）。
    pub(super) att: u16,
    pub(super) stage: Stage,
    /// エンベロープのレートを決めるキーコード（0〜31）。
    pub(super) keycode: u8,
    /// 音量（`v`）で足す減衰量（キャリアだけ。TL の単位）。
    pub(super) vol_tl: u8,
    /// LFO の音量の揺れで足す減衰量（エンベロープの単位。AM が 1 のときだけ 0 以外）。
    pub(super) am_att: u8,
}

impl Operator {
    pub(super) const OFF: Self = Self {
        p: OpParams::ZERO,
        phase: 0,
        inc: 0,
        att: ATT_MAX,
        stage: Stage::Off,
        keycode: 0,
        vol_tl: 0,
        am_att: 0,
    };

    /// 鳴らし始める：アタックへ。アタックのレートが 62 以上で、鳴り終わっていればすぐ最大の大きさ。
    ///
    /// 位相は、鳴り終わっている（[`Stage::Off`]）ときだけ 0 に戻す。まだ鳴っている（リリースの途中・
    /// 続けて弾いた）ときに戻すと、波形が途中から 0 へ飛んでプチノイズになるので、続きから鳴らす
    /// （ソフトシンセの一般的な動き。止まった状態から弾いたときの立ち上がりは毎回同じ）。
    pub(super) fn key_on(&mut self) {
        let silent = self.stage == Stage::Off;
        if silent {
            self.phase = 0;
        }
        self.stage = Stage::Attack;
        // 最速のアタックは、止まった状態からはすぐ最大にする。鳴っている途中からは、大きさが飛ぶと
        // プチノイズになるので、最速の段（1 拍で残りの半分）で近づける（約 0.5ms）
        if silent && self.rate(self.p.ar) >= 62 {
            self.att = 0;
            self.stage = Stage::Decay;
        }
    }

    /// 離す：リリースへ（鳴っていなければ何もしない）。
    pub(super) fn key_off(&mut self) {
        if self.stage != Stage::Off {
            self.stage = Stage::Release;
        }
    }

    /// 音色のレート（0〜31）を、キースケールを含めた実際のレート（0〜63）にする。0 は進まない。
    fn rate(&self, r: u8) -> u8 {
        if r == 0 {
            return 0;
        }
        let ks = self.keycode >> (3 - self.p.ks);
        (2 * r + ks).min(63)
    }

    /// サステインに入る減衰量（SL 15 は 93dB）。
    fn sustain_level(&self) -> u16 {
        if self.p.sl == 15 {
            31 << 5
        } else {
            u16::from(self.p.sl) << 5
        }
    }

    /// エンベロープを 1 拍進める（`counter` は拍の数。チップの時計で決まった間隔で呼ぶ）。
    pub(super) fn eg_tick(&mut self, counter: u32) {
        let rate = match self.stage {
            Stage::Attack => self.rate(self.p.ar),
            Stage::Decay => self.rate(self.p.dr),
            Stage::Sustain => self.rate(self.p.sr),
            // リリースは 4 ビットのレートを 2 倍 + 1 にして同じ表で引く
            Stage::Release => self.rate(self.p.rr * 2 + 1),
            Stage::Off => return,
        };
        if rate == 0 {
            return;
        }
        let (row, shift) = if rate < 48 {
            (usize::from(rate & 3), 11 - u32::from(rate >> 2))
        } else if rate < 60 {
            (4 + usize::from(rate - 48), 0)
        } else {
            (16, 0)
        };
        if counter & ((1 << shift) - 1) != 0 {
            return;
        }
        let step = u16::from(EG_STEPS[row][((counter >> shift) & 7) as usize]);
        match self.stage {
            Stage::Attack => {
                // 減衰量が 0 に近いほどゆっくり近づく（指数の形）
                // 切り上げにして、0 の手前で止まらないようにする（step が 0 の拍は動かない）
                let down = ((u32::from(self.att) + 1) * u32::from(step) + 15) >> 4;
                self.att = self.att.saturating_sub(down as u16);
                if self.att == 0 {
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                self.att = (self.att + step).min(ATT_MAX);
                if self.att >= self.sustain_level() {
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.att = (self.att + step).min(ATT_MAX),
            Stage::Release => {
                self.att = (self.att + step).min(ATT_MAX);
                if self.att >= ATT_MAX {
                    self.stage = Stage::Off;
                }
            }
            Stage::Off => {}
        }
    }

    /// 1 サンプルの出力（符号つき、±[`OUT_MAX`]）。`modulation` は位相のずれ（波形の位置の単位、1024 で
    /// 1 周期）。位相は呼んだ後に進む。
    pub(super) fn output(&mut self, modulation: i32) -> i32 {
        let index = ((self.phase >> 22) as i32 + modulation) & 1023;
        self.phase = self.phase.wrapping_add(self.inc);
        if self.stage == Stage::Off {
            return 0;
        }
        let total = u32::from(self.att)
            + (u32::from(self.p.tl) << 3)
            + (u32::from(self.vol_tl) << 3)
            + u32::from(self.am_att);
        if total >= u32::from(ATT_MAX) {
            return 0;
        }
        let quarter = index >> 8;
        let mut i = (index & 255) as usize;
        if quarter & 1 == 1 {
            i = 255 - i;
        }
        let level = u32::from(LOG_SIN[i]) + (total << 2);
        let shift = level >> 8;
        if shift >= 14 {
            return 0;
        }
        let v = i32::from(EXP[(level & 255) as usize] >> shift);
        if quarter >= 2 {
            -v
        } else {
            v
        }
    }

    /// 鳴り終わっているか（リリースも終わった）。
    pub(super) fn is_silent(&self) -> bool {
        self.stage == Stage::Off
    }
}
