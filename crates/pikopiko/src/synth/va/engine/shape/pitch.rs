//! 音程：本体の音程エフェクト（ポルタメント・`@vib`・`@detune`）の小さな変化を、次の値が来るまでの
//! 間に直線でつなぐ（`PitchGlide`）。1 フレームごとの段（ジッパーノイズ）を消すため。大きな跳びと
//! 新しい音はすぐに切り替える。鍵盤の番号とセントから周波数を求める `key_freq` もここに置く。
//!
//! 途中の値は整数（セント × 256）で内分し、どの環境でも同じ音にする。

use super::*;

/// 音程の変化をなめらかにつなぐ上限（セント × 256）。
///
/// 本体の音程エフェクト（ポルタメント `{ }`・`@vib`・`@detune`）は 1 フレーム（既定 1/60 秒）ごとに
/// [`Synth::set_pitch`] を呼ぶ。そのたびに周波数を一気に変えると、なめらかに滑るはずの音程が階段になり、
/// 倍音の多い音ほど「ジリジリ」と歪んだように聞こえる（ジッパーノイズ）。そこで 1 フレーム分の小さな変化は、
/// 次の値が来るまでの間に直線でつなぐ。
///
/// 一方、アルペジオ（`@arp`）や `@detune` の大きな跳びは、わざと段で切り替える表現なので、つながずに
/// すぐ変える。その境目がこの値（150 セント）：アルペジオは多くが 3 半音以上、ポルタメントは 1 フレームで
/// 1.5 半音より大きく動くほど速いと段がほとんど聞こえない。1 半音のトリルは少しなめらかになる。
pub(in crate::synth::va::engine) const PITCH_GLIDE_MAX_Q8: i32 = 150 * 256;

/// 音程の変化をつなぐ時間の既定（秒）。1 フレーム（1/60 秒）。
pub(in crate::synth::va::engine) const PITCH_GLIDE_SECS: f32 = 1.0 / 60.0;

/// 前の [`Synth::set_pitch`] からの間隔をつなぐ時間に使う範囲（秒）。`#frame 50` の曲（1/50 秒）にも合わせる。
/// 範囲の外（変化が止まっていた後など）は既定の 1 フレームを使う。
pub(in crate::synth::va::engine) const PITCH_GLIDE_MIN_SECS: f32 = 0.010;

pub(in crate::synth::va::engine) const PITCH_GLIDE_MAX_SECS: f32 = 0.025;

/// つないでいる間に周波数を求め直す間隔（サンプル）。48kHz で約 0.17ms ごと。
pub(in crate::synth::va::engine) const PITCH_GLIDE_UPDATE: u32 = 8;

/// 音程のずれをつなぐ状態（[`Channel::set_pitch_target`]）。`len` が 0 ならつないでいない。
#[derive(Clone, Copy, Default)]
pub(in crate::synth::va::engine) struct PitchGlide {
    /// つなぎ始めの値と目標の値（セント × 256）。
    pub(in crate::synth::va::engine) start: i32,
    pub(in crate::synth::va::engine) target: i32,
    /// つなぐ長さと、進んだ量（サンプル）。
    pub(in crate::synth::va::engine) len: u32,
    pub(in crate::synth::va::engine) pos: u32,
    /// 前の `set_pitch` からのサンプル数（次につなぐ時間を決めるのに使う）。
    pub(in crate::synth::va::engine) since: u32,
}

/// つないだ音（`&`）で高さが変わるときに、前の高さから滑らせる状態（`glide`、ミリ秒）。
///
/// 弦楽器や歌の人は、同じ弓・同じ息のまま指や声で高さを移すので、高さは段差にならず数十 ms で
/// 滑らかに移る（指が弦を押さえ直す間に弦の長さが連続に変わる）。ポルタメント（`{ }`）は音符の長さ
/// 全体で動くので、移り目だけを短く滑らせる口として別に持つ。前の高さとの差（セント）を
/// オフセットとして持ち、S 字（smoothstep）で 0 まで戻す。動いている途中でまた高さが変われば、
/// その時点のオフセットから新しい差を足して始め直す（段差を作らない）。新しく弾いた音では使わない。
#[derive(Clone, Copy, Default)]
pub(in crate::synth::va::engine) struct LegatoGlide {
    /// 始めたときのオフセット（セント。正なら今の鍵より高い所から下りてくる）。
    pub(in crate::synth::va::engine) from: f32,
    /// 滑らせる長さと、進んだ量（サンプル）。`pos >= len` なら止まっている。
    pub(in crate::synth::va::engine) len: u32,
    pub(in crate::synth::va::engine) pos: u32,
    /// 移り目で弓を緩める深さ(dB)と、その長さ・進んだ量（サンプル）。
    pub(in crate::synth::va::engine) dip_db: f32,
    pub(in crate::synth::va::engine) dip_len: u32,
    pub(in crate::synth::va::engine) dip_pos: u32,
}

/// 移り目で弓を緩める長さ(秒)。録音では 50〜150ms。
pub(in crate::synth::va::engine) const GLIDE_DIP_SECS: f32 = 0.07;

/// 弓を緩めたときの暗くなり方（1dB あたりのカットオフの動き。LFO と同じ単位）。
pub(in crate::synth::va::engine) const GLIDE_DIP_CUTOFF: f32 = 0.03;

impl LegatoGlide {
    /// 滑らせても緩めてもいないか（[`LegatoGlide::step`] と [`LegatoGlide::step_dip`] が何も変えない）。
    pub(in crate::synth::va::engine) fn is_still(&self) -> bool {
        self.pos >= self.len && self.dip_pos >= self.dip_len
    }

    /// 移り目で弓を緩め始める（`db` 下げて戻す）。
    pub(in crate::synth::va::engine) fn start_dip(&mut self, db: f32, sr: f32) {
        self.dip_db = db;
        self.dip_len = ((GLIDE_DIP_SECS * sr) as u32).max(1);
        self.dip_pos = 0;
    }

    /// 弓を緩める深さの今の割合（0〜1、山の形）を返して 1 サンプル進める。緩めていなければ 0。
    pub(in crate::synth::va::engine) fn step_dip(&mut self) -> f32 {
        if self.dip_pos >= self.dip_len {
            return 0.0;
        }
        let x = self.dip_pos as f32 / self.dip_len as f32;
        self.dip_pos += 1;
        // 0 から始まって 0 に戻る山（端で段差を作らない）
        let s = m::sin(x * core::f32::consts::PI);
        s * s
    }

    /// 鍵が `jump` セント変わった（前の鍵 − 新しい鍵）ので、`ms` ミリ秒で滑らせ始める。
    pub(in crate::synth::va::engine) fn start(&mut self, jump: f32, ms: f32, sr: f32) {
        self.from = self.offset() + jump;
        self.len = ((ms * 0.001 * sr) as u32).max(1);
        self.pos = 0;
    }

    /// 今のオフセット（セント）。
    pub(in crate::synth::va::engine) fn offset(&self) -> f32 {
        if self.pos >= self.len {
            return 0.0;
        }
        let x = self.pos as f32 / self.len as f32;
        self.from * (1.0 - x * x * (3.0 - 2.0 * x))
    }

    /// 1 サンプル進め、発振器の高さに掛ける倍率を返す（止まっていれば 1）。
    pub(in crate::synth::va::engine) fn step(&mut self) -> f32 {
        if self.pos >= self.len {
            return 1.0;
        }
        let k = m::exp2(self.offset() / 1200.0);
        self.pos += 1;
        k
    }
}

/// 鍵と音程のずれ（セント × 256）から周波数。
pub(in crate::synth::va::engine) fn key_freq(key: u8, cents_q8: i32) -> f32 {
    let semis = key as f32 - 69.0 + cents_q8 as f32 / 25600.0;
    440.0 * m::exp2(semis / 12.0)
}
