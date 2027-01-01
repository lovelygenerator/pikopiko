//! 粒を作る・読む：間隔、新しい粒の位置と高さ、凍結の継ぎ目、バッファと録音（`%gr_src`）の読み出し。

use super::*;

impl GranularFx {
    /// 粒を読む録音を切り替える（同じ録音のあいだは何もしない）。切り替わったときは、鳴っている粒を止める
    /// （読む場所の意味が変わるため）。
    pub(super) fn sync_source(&mut self, src: Option<GrainSource<'_>>, sample_rate: f32) {
        match (src, self.src.as_ref()) {
            (Some(s), Some(cur)) if Arc::ptr_eq(cur, s.data) => {}
            (Some(s), _) => {
                self.src = Some(Arc::clone(s.data));
                self.src_ratio = s.rate as f64 / sample_rate as f64;
                self.src_root_hz = s
                    .root_key
                    .map_or(0.0, |k| 440.0 * m::exp2((k as f32 - 69.0) / 12.0));
                self.grains = [Grain::default(); SLOTS];
            }
            (None, Some(_)) => {
                self.src = None;
                self.grains = [Grain::default(); SLOTS];
            }
            (None, None) => {}
        }
    }

    /// 粒と粒の間隔（サンプル）。優先順は、音の高さに合わせる（`gr_track`）→ 拍に合わせる
    /// （`gr_sync`、16 分音符 ÷ 値）→ 重なる数で決める（`gr_count`、粒の長さ ÷ 数）→
    /// 1 秒あたりの数（`gr_density`）。
    pub(super) fn interval(p: &Params<'_>, sample_rate: f32) -> f64 {
        let sr = sample_rate as f64;
        let secs = if p.raw(param::GR_TRACK) != 0 {
            let hz = if p.note_hz > 0.0 {
                p.note_hz
            } else {
                TRACK_FALLBACK_HZ
            };
            1.0 / hz as f64
        } else if p.raw(param::GR_SYNC) > 0 {
            60.0 / p.bpm.max(1.0) as f64 / 4.0 / p.raw(param::GR_SYNC) as f64
        } else if p.raw(param::GR_COUNT) > 0 {
            p.get(param::GR_SIZE) as f64 / 1000.0 / p.raw(param::GR_COUNT) as f64
        } else {
            1.0 / p.get(param::GR_DENSITY).max(1.0) as f64
        };
        (secs * sr).max(1.0)
    }

    /// 新しい粒を 1 つ作る（空きがなければ作らない）。
    /// `elapsed` は、粒が本当に始まった時刻から今のサンプルまでの端数（0〜1 サンプル）。
    pub(super) fn spawn(&mut self, sample_rate: f32, elapsed: f64) {
        // 鳴っている粒（消えていく途中のものを除く）が上限なら、いちばん古い粒を短く消していく
        let live = self.grains.iter().filter(|g| g.on && g.fade == 0).count();
        if live >= MAX_GRAINS {
            let oldest = self
                .grains
                .iter_mut()
                .filter(|g| g.on && g.fade == 0)
                .max_by_key(|g| g.age);
            if let Some(g) = oldest {
                let k = ((STEAL_SECS * sample_rate) as u32).max(1);
                g.fade = k;
                g.fade_len = k;
            }
        }
        let Some(slot) = self.grains.iter().position(|g| !g.on) else {
            return;
        };
        let s = self.shape;
        let src_len = self.src.as_ref().map(|d| d.len());
        let n = src_len.unwrap_or(self.buf.len()) as f64;
        let len = ((s.size_ms / 1000.0 * sample_rate) as u32).max(16);
        // 高さ：24 = ずれなし（半音単位）に、コードの音と `gr_jitter` セントのばらつき
        let chord = if s.chord > 0 {
            self.chord_semis(&s)
        } else {
            0.0
        };
        // 和音の音ごと（`gr_voices`）：選んだ音の高さに速さを合わせる。録音から読むときは、
        // `gr_track` なら録音の元の高さとの比で（元の高さがあるとき）、録っている音から読むときは
        // 1 音目との比で決める
        let voice = self.voice_hz(&s);
        let mut pitch_shift = 0.0;
        let target_hz = voice.unwrap_or(s.note_hz);
        if src_len.is_some() {
            if s.track && self.src_root_hz > 0.0 && target_hz > 0.0 {
                pitch_shift = 12.0 * m::ln(target_hz / self.src_root_hz) / core::f32::consts::LN_2;
            }
        } else if let Some(t) = voice {
            if s.note_hz > 0.0 {
                pitch_shift = 12.0 * m::ln(t / s.note_hz) / core::f32::consts::LN_2;
            }
        }
        // 粒の中の高さとばらつきは、スケールを選んでいればその音へ丸める（コードの音と和音の音の分は
        // もともと音階の上にあるので丸めない）
        let own = quantize(s.pitch - 24.0 + s.jitter / 100.0 * self.signed(), s.quant);
        let semis = (own + chord + pitch_shift).clamp(-MAX_SEMIS, MAX_SEMIS);
        let src_ratio = if src_len.is_some() {
            self.src_ratio
        } else {
            1.0
        };
        let ratio = m::exp2(semis / 12.0) as f64 * src_ratio;
        let reverse = self.unit() * 100.0 < s.reverse;
        let pos = if src_len.is_some() {
            // 録音から読む：読む位置 `gr_pos` は録音の長さに対する割合。ばらつきは録音の側のサンプルで測る
            let span = (n - 2.0 * GUARD).max(1.0);
            let spread = (s.spread * SPREAD_SECS * sample_rate * self.signed()) as f64 * src_ratio;
            let start = (GUARD + span * s.pos as f64 + spread).clamp(0.0, n - 1.0);
            let travel = ratio * len as f64;
            let step = if reverse { -ratio } else { ratio };
            ((if reverse { start + travel } else { start }) + step * elapsed).rem_euclid(n)
        } else {
            // 粒の終わりで、書く位置から何サンプル後ろにいるか = 始まり + delta。始まりの端数
            // （`elapsed`、1 サンプルまで）の分も進むので、1 サンプル長い粒として範囲を求める
            let span = len as f64 + 1.0;
            let travel = ratio * span;
            let delta = if reverse { travel } else { -travel } + if s.frozen { 0.0 } else { span };
            let lo = GUARD.max(GUARD - delta);
            let hi = (n - GUARD).min(n - GUARD - delta);
            if hi < lo {
                return;
            }
            let spread = (s.spread * SPREAD_SECS * sample_rate * self.signed()) as f64;
            let base = lo + (hi - lo) * s.pos as f64;
            let mut delay = (base + spread).clamp(lo, hi);
            if s.align > 0.0 {
                // 位相合わせ：読み始めを、書く位置から音の 1 周期の整数倍だけ前にそろえる。音の波形の
                // 同じ所から読み始めるので、重なる粒の位相がそろい、音程感がはっきりする
                let k = (delay / s.align).round();
                delay = [k, k + 1.0, k - 1.0]
                    .into_iter()
                    .map(|k| k * s.align)
                    .find(|d| (lo..=hi).contains(d))
                    .unwrap_or(delay);
            }
            // 粒が始まった時刻（`elapsed` サンプル前）の書く位置から測り、今までに進んだ分を足す
            let step = if reverse { -ratio } else { ratio };
            (self.write as f64 - delay - elapsed + step * elapsed).rem_euclid(n)
        };
        // 左右：`gr_width` の幅でばらす（中央で左右とも 1）。音量：`gr_ljit` の分だけ下げる方向にばらす
        let pan = s.width * self.signed();
        let level = 1.0 - s.ljit * self.unit();
        // 重なる粒の数と粒の音量の形の力（ハン窓なら 0.375）で、粒の音全体の大きさをそろえる。
        // 形を変えても大きさが変わらない。粒の数は MAX_GRAINS で頭打ちになるので、重なりもそこで止める
        let overlap = (len as f64 / s.interval).min(MAX_GRAINS as f64);
        let norm = level / ((overlap * s.power as f64).max(1.0) as f32).sqrt();
        self.grains[slot] = Grain {
            on: true,
            pos,
            step: if reverse { -ratio } else { ratio },
            age: 0,
            len,
            t0: elapsed as f32,
            fade: 0,
            fade_len: 0,
            gain: [(1.0 - pan).sqrt() * norm, (1.0 + pan).sqrt() * norm],
        };
    }

    /// 凍結を切り替えたときに、書く位置の継ぎ目を整える。継ぎ目の前（いちばん新しい音の終わり）を
    /// 0 へ下げ、凍結するなら継ぎ目の後ろ（いちばん古い音の始まり）を 0 から上げる。録り直すなら、
    /// これから録る音を 0 から上げる。どれも [`SEAM_SECS`] の長さで、確保はしない。
    pub(super) fn mend_seam(&mut self, frozen: bool) {
        let n = self.buf.len();
        let k = self.seam;
        for i in 0..k {
            let gain = i as f32 / k as f32;
            // 継ぎ目の i サンプル前（i = 0 が継ぎ目のすぐ前）
            let before = (self.write + n - 1 - i) % n;
            self.buf[before] = self.buf[before].map(|v| v * gain);
            if frozen {
                let after = (self.write + i) % n;
                self.buf[after] = self.buf[after].map(|v| v * gain);
            }
        }
        self.fade_in = if frozen { 0 } else { k };
    }

    /// バッファの端数の位置を左右とも読む（4 点のエルミート補間）。直線補間より高い音域が
    /// 落ちにくく、粒を高くしたときの折り返しのざらつきも少ない。録音（`gr_src`）はモノラルなので
    /// 左右に同じ値を返す。
    pub(super) fn read(&self, pos: f64) -> [f32; 2] {
        let f = (pos - pos.floor()) as f32;
        if let Some(src) = self.src.as_deref() {
            let n = src.len();
            let i = pos as usize % n;
            let v = crate::mixer::dsp::hermite(
                [
                    src[(i + n - 1) % n],
                    src[i],
                    src[(i + 1) % n],
                    src[(i + 2) % n],
                ],
                f,
            );
            return [v, v];
        }
        let buf = &self.buf;
        let n = buf.len();
        let i = pos as usize % n;
        let y = [
            buf[(i + n - 1) % n],
            buf[i],
            buf[(i + 1) % n],
            buf[(i + 2) % n],
        ];
        [0, 1].map(|c| crate::mixer::dsp::hermite([y[0][c], y[1][c], y[2][c], y[3][c]], f))
    }
}
