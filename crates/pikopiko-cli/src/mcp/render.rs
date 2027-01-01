//! `render_mml` の本体：曲を WAV（`stems` ならトラックごとの WAV＝ステムも）か VGM に書き出し、
//! 耳で確かめられない AI のために音の数値を返す。
//!
//! 音の作り方（EQ → フェード → ラウドネス、ソロで鳴らすステム、トラックごとの数値）はコマンドラインの
//! `render`（`--eq`・`--fade`・`--lufs`・`--stems`・`--report`）と同じ部品 [`crate::finish`] を使う。
//! 同じ曲・同じ設定なら、CLI と同じ音・同じ数値になる。
//!
//! 守っている約束：
//! - 書くのは [`Config::out_dir`] の中だけ。ステムの名前も `name`（検査済み）とトラック名（ASCII に直す）
//!   から作るので、利用者がパスを渡す口はない。[`Config::write_files`] が `false`（HTTP）なら何も書かない。
//! - 重さの上限：曲全体の長さは [`Config::max_render_secs`] まで。トラックごとの数値とステムは、
//!   トラックの数だけ曲を書き出し直すので、`長さ × (トラック数 + 1)` もこの上限と比べる（`stems` なら
//!   超えるとツールのエラー、`stems` なしならトラックごとの数値を省いて理由を添える。今まで通った
//!   呼び出しが、数値を足したせいで失敗しないようにするため）。
//! - `stems` を渡さない呼び出しは、今までと同じファイル名・同じ音・同じキー（足したのは `sections.tracks`
//!   と、省いたときの `tracks_omitted` だけ）。

use super::*;
use crate::finish::{self, RenderSettings};

/// ステム 1 つ分の返事（`render.stems` の 1 項目）と、音声として埋めるための WAV。
struct StemOut {
    entry: Map<String, Value>,
    /// 埋め込みの候補のときだけ持つ（埋めないなら作ったそばから捨てる）。
    wav: Option<Vec<u8>>,
}

/// 確かめた `render_mml` の引数（範囲の外や知らない名前はここまでにツールのエラーにしてある）。
struct RenderPlan {
    sample_rate: u32,
    loops: u32,
    /// 出力の EQ（`sample_rate` で係数を作ったもの）。
    eq: Option<pikopiko::runtime::output::EqSettings>,
    /// VGM に書くなら `Some`（`true` なら gzip の `.vgz`）。WAV なら `None`。
    vgm: Option<bool>,
    stems: bool,
}

/// WAV の書き出しの結果のうち、`render` の JSON に載せるもの（JSON の組み立ては [`PikoServer::render_json`]）。
struct RenderSummary<'a> {
    /// 書いたファイル（ファイルを書かない設定なら `None`）。
    path: Option<&'a std::path::Path>,
    /// 曲全体の WAV の大きさ（バイト）。
    wav_bytes: usize,
    sample_rate: u32,
    loops: u32,
    /// `lufs` の目標と、測った結果（無音で測れなければ `None`）。
    lufs: Option<(f64, Option<finish::LufsGain>)>,
    /// 曲全体の音（EQ・フェード・ラウドネスのあと）。
    samples: &'a [[f32; 2]],
    /// トラックごとの数値（省いたときは空）。
    levels: Vec<pikopiko::report::song::TrackLevel>,
    /// 音を埋めたか。
    embed: bool,
    /// 埋めたかったが大きすぎて省いたとき、埋めようとした大きさ（バイト）。
    audio_omitted: Option<usize>,
    /// トラックごとの数値を、重さの上限で省いたときの理由の文。
    tracks_omitted: Option<String>,
    /// `stems` のときの、ステムごとの項目。
    stems: Option<Vec<Value>>,
}

impl PikoServer {
    /// `render_mml`：引数を確かめ、曲を翻訳して書き出す（VGM は `do_render_vgm`）。
    pub fn do_render(&self, args: &RenderArgs) -> CallToolResult {
        let plan = match self.validate_render_args(args) {
            Ok(p) => p,
            Err(e) => return e,
        };
        let RenderPlan {
            sample_rate,
            loops,
            stems,
            ..
        } = plan;
        let (song, check) = match self.compile_song(
            &args.mml,
            args.dialect.as_deref(),
            args.includes.as_ref(),
            "mcp-tool-what-render",
        ) {
            Ok(v) => v,
            Err(e) => return e,
        };
        if let Some(gzip) = plan.vgm {
            return self.do_render_vgm(args, &song, &check, gzip);
        }
        let info = pikopiko::describe(&song);
        let looped = info.duration_secs - info.loop_secs.unwrap_or(0.0);
        let total_secs = info.duration_secs + f64::from(loops) * looped;
        if total_secs > self.config.max_render_secs {
            let max = self.config.max_render_secs;
            return tool_error(self.tr(
                "mcp-tool-too-long",
                &[
                    ("secs", format!("{total_secs:.1}")),
                    ("max", format!("{max:.0}")),
                ],
            ));
        }
        // トラックごとの数値とステムは、トラックの数だけ曲を書き出し直す。重さは曲全体の分と合わせて見積もる
        let tracks = finish::stem_tracks(&song);
        let renders = tracks.len() + 1;
        let load_secs = total_secs * renders as f64;
        let per_track = load_secs <= self.config.max_render_secs;
        let load_args = || {
            vec![
                ("renders", renders.to_string()),
                ("tracks", tracks.len().to_string()),
                ("secs", format!("{load_secs:.1}")),
                ("max", format!("{:.0}", self.config.max_render_secs)),
            ]
        };
        if stems && !per_track {
            return tool_error(self.tr("mcp-tool-stems-too-long", &load_args()));
        }
        // ループしないときは `None`（曲全体は今までと同じ鳴らし方。ステムも CLI の `--loops` なしと同じ）
        let settings = RenderSettings::default()
            .with_rate(sample_rate)
            .with_loops((loops > 0).then_some(loops))
            .with_eq(plan.eq)
            .with_fade(args.fade);
        // コマンドラインの `render` と同じ順：EQ → フェード（ここまで `finish::render`）→ ラウドネス
        let mut samples = finish::render(&song, &settings, None);
        let lufs = args.lufs.map(|target| {
            let g = finish::loudness_gain(&samples, sample_rate, target);
            if let Some(g) = &g {
                finish::apply_gain(&mut samples, g.gain);
            }
            (target, g)
        });
        let wav = pikopiko::export::wav::encode_pcm16_with_meta(&samples, sample_rate, &song.meta);

        let name = args.name.clone().unwrap_or_else(|| {
            let sample_rate_bytes = sample_rate.to_le_bytes();
            let loops_bytes = loops.to_le_bytes();
            // EQ・フェード・ラウドネスは、渡したときだけ足す（渡さない呼び出しは今までと同じ名前のまま）
            let fade_bytes = args.fade.map(f64::to_le_bytes);
            let lufs_bytes = args.lufs.map(f64::to_le_bytes);
            let mut tail: Vec<&[u8]> = Vec::new();
            if let Some(e) = &args.eq {
                tail.push(b"eq");
                tail.push(e.as_bytes());
            }
            if let Some(b) = &fade_bytes {
                tail.push(b"fade");
                tail.push(b);
            }
            if let Some(b) = &lufs_bytes {
                tail.push(b"lufs");
                tail.push(b);
            }
            default_render_name(args, &[&sample_rate_bytes, &loops_bytes], &tail)
        });
        // ファイルを書かない設定（HTTP）：音は結果に埋めるので、大きすぎれば短くしてもらう
        if !self.config.write_files && wav.len() > AUDIO_EMBED_LIMIT {
            return tool_error(self.tr(
                "mcp-tool-audio-too-big",
                &[
                    ("bytes", wav.len().to_string()),
                    ("max", AUDIO_EMBED_LIMIT.to_string()),
                ],
            ));
        }
        let path = if self.config.write_files {
            let path = self.config.out_dir.join(format!("{name}.wav"));
            match self.write_output(path, &wav) {
                Ok(path) => Some(path),
                Err(e) => return e,
            }
        } else {
            None
        };

        // ファイルを書かないときは、指定がなくても音を埋める（返す方法がほかにない）
        let want_audio = args.include_audio.unwrap_or(!self.config.write_files);

        // トラックごとの数値（`render --report` の `tracks` と同じ）と、`stems` ならステム。
        // ステムの音は、ファイルを書くとき（HTTP でないとき）だけ埋め込みの候補にする
        let gain = lufs.as_ref().and_then(|(_, g)| g.as_ref().map(|g| g.gain));
        let keep_stem_audio = stems && want_audio && self.config.write_files;
        let mut levels = Vec::new();
        let mut stem_outs: Vec<StemOut> = Vec::new();
        if per_track {
            let results = finish::map_stems(&song, &settings, gain, |track, solo| {
                let level = pikopiko::report::song::track_level(track, solo, sample_rate);
                let out = stems
                    .then(|| self.stem_out(&name, track, solo, sample_rate, &song, &level))
                    .transpose()?
                    .map(|mut out| {
                        if !keep_stem_audio {
                            out.wav = None;
                        }
                        out
                    });
                Ok((level, out))
            });
            for result in results {
                match result {
                    Ok((level, out)) => {
                        levels.push(level);
                        stem_outs.extend(out);
                    }
                    Err(e) => return e,
                }
            }
        }
        // 埋め込める大きさ（1 MiB）は、曲全体とステムを合わせて数える
        let audio_bytes = wav.len()
            + stem_outs
                .iter()
                .filter_map(|o| o.wav.as_ref().map(Vec::len))
                .sum::<usize>();
        let embed = want_audio && audio_bytes <= AUDIO_EMBED_LIMIT;
        let mut stem_audio = Vec::new();
        let stem_entries = stems.then(|| {
            stem_outs
                .into_iter()
                .map(|out| {
                    stem_audio.extend(out.wav);
                    Value::Object(out.entry)
                })
                .collect()
        });
        let render = self.render_json(
            args,
            RenderSummary {
                path: path.as_deref(),
                wav_bytes: wav.len(),
                sample_rate,
                loops,
                lufs,
                samples: &samples,
                levels,
                embed,
                audio_omitted: (want_audio && !embed).then_some(audio_bytes),
                tracks_omitted: (!per_track && !tracks.is_empty())
                    .then(|| self.tr("mcp-tool-tracks-omitted", &load_args())),
                stems: stem_entries,
            },
            &song,
        );
        let mut result = CallToolResult::structured(report_json(
            &check,
            vec![("render", Value::Object(render))],
        ));
        if embed {
            // 曲全体、続いてステムをトラックの順に
            for bytes in std::iter::once(&wav).chain(&stem_audio) {
                result
                    .content
                    .push(ContentBlock::audio(base64(bytes), "audio/wav"));
            }
        }
        result
    }

    /// `render_mml` の引数を、曲を読む前に確かめる。順は今までと同じ（最初の誤りだけを返す）：
    /// サンプルレート → ループの回数 → 名前 → EQ → フェード → ラウドネス → 形式 → ステムと VGM の組み合わせ。
    fn validate_render_args(&self, args: &RenderArgs) -> Result<RenderPlan, CallToolResult> {
        let sample_rate = args.sample_rate.unwrap_or(44_100);
        if !SAMPLE_RATE_RANGE.contains(&sample_rate) {
            let (lo, hi) = (SAMPLE_RATE_RANGE.start(), SAMPLE_RATE_RANGE.end());
            return Err(tool_error(self.tr(
                "mcp-tool-bad-sample-rate",
                &[
                    ("value", sample_rate.to_string()),
                    ("min", lo.to_string()),
                    ("max", hi.to_string()),
                ],
            )));
        }
        let loops = args.loops.unwrap_or(0);
        if loops > MAX_LOOPS {
            return Err(tool_error(self.tr(
                "mcp-tool-bad-loops",
                &[("value", loops.to_string()), ("max", MAX_LOOPS.to_string())],
            )));
        }
        if let Some(n) = &args.name {
            if !valid_file_name(n) {
                return Err(tool_error(self.tr("mcp-tool-bad-name", &[])));
            }
        }
        // EQ の誤りのキーは CLI と形が違う（`mcp-tool-bad-eq`）ので、種類ごとに文を選ぶ
        let eq = match args.eq.as_deref().map(|e| crate::eq::parse(e, sample_rate)) {
            None => None,
            Some(Ok(eq)) => Some(eq),
            Some(Err(crate::eq::EqTextError::Item(item))) => {
                return Err(tool_error(self.tr(
                    "mcp-tool-bad-eq",
                    &[("item", item), ("names", crate::eq::names())],
                )));
            }
            Some(Err(crate::eq::EqTextError::TooMany)) => {
                return Err(tool_error(self.tr(
                    "mcp-tool-eq-too-many",
                    &[("max", pikopiko::runtime::output::MAX_BANDS.to_string())],
                )));
            }
        };
        if let Some(f) = args.fade {
            if !(FADE_RANGE.contains(&f)) {
                return Err(tool_error(self.tr(
                    "mcp-tool-bad-fade",
                    &[
                        ("value", f.to_string()),
                        ("min", FADE_RANGE.start().to_string()),
                        ("max", FADE_RANGE.end().to_string()),
                    ],
                )));
            }
        }
        if let Some(l) = args.lufs {
            if !(LUFS_RANGE.contains(&l)) {
                return Err(tool_error(self.tr(
                    "mcp-tool-bad-lufs",
                    &[
                        ("value", l.to_string()),
                        ("min", LUFS_RANGE.start().to_string()),
                        ("max", LUFS_RANGE.end().to_string()),
                    ],
                )));
            }
        }
        let vgm = match args.format.as_deref() {
            None | Some("wav") => None,
            Some("vgm") => Some(false),
            Some("vgz") => Some(true),
            Some(f) => {
                return Err(tool_error(
                    self.tr("mcp-tool-unknown-render-format", &[("name", f.to_string())]),
                ));
            }
        };
        // ステムはサンプル列から作るので、音を作らない VGM（レジスタの記録）とは組み合わせられない
        let stems = args.stems.unwrap_or(false);
        if stems && vgm.is_some() {
            return Err(tool_error(self.tr("mcp-tool-stems-vgm", &[])));
        }
        Ok(RenderPlan {
            sample_rate,
            loops,
            eq,
            vgm,
            stems,
        })
    }

    /// WAV の書き出しの `render` の JSON。キーの順は今までと同じ（足したキーは後ろ。`stems` を渡さない
    /// 呼び出しの形を変えないため）：`path`・`bytes`・`sample_rate`・`loops`・`eq`・`fade`・`lufs`・`frames`・
    /// `duration_secs`・`stats`・`sections`・`audio_embedded`・`audio_omitted`・`tracks_omitted`・`stems`。
    fn render_json(
        &self,
        args: &RenderArgs,
        out: RenderSummary<'_>,
        song: &pikopiko::Song,
    ) -> Map<String, Value> {
        let mut render = Map::new();
        if let Some(path) = out.path {
            render.insert("path".into(), json!(path.display().to_string()));
        }
        render.insert("bytes".into(), json!(out.wav_bytes));
        render.insert("sample_rate".into(), json!(out.sample_rate));
        render.insert("loops".into(), json!(out.loops));
        if let Some(e) = &args.eq {
            render.insert("eq".into(), json!(e));
        }
        if let Some(f) = args.fade {
            render.insert("fade".into(), json!(f));
        }
        if let Some((target, g)) = &out.lufs {
            // 無音で測れなければ measured は null、倍率は掛けない（gain_db 0）
            let (measured, gain_db, limited) = match g {
                Some(g) => (
                    json!(g.measured),
                    json!(20.0 * f64::from(g.gain).log10()),
                    g.limited,
                ),
                None => (Value::Null, json!(0.0), false),
            };
            render.insert(
                "lufs".into(),
                json!({
                    "target": target,
                    "measured": measured,
                    "gain_db": gain_db,
                    "limited": limited,
                }),
            );
        }
        render.insert("frames".into(), json!(out.samples.len()));
        render.insert(
            "duration_secs".into(),
            json!(out.samples.len() as f64 / f64::from(out.sample_rate)),
        );
        render.insert(
            "stats".into(),
            serde_json::to_value(audio_stats(out.samples, out.sample_rate)).unwrap_or(Value::Null),
        );
        // 区間（`@mark`、なければ 8 小節）ごとの音量・帯域・広がりと、音量差などの注意。
        // トラックごとの数値は、CLI の `render --report --json` と同じく `tracks` に入れる
        let mut report = pikopiko::report::song::analyze(song, out.samples, out.sample_rate);
        report.tracks = out.levels;
        let mix = crate::mix::analyze(song, out.samples, out.sample_rate, &report);
        render.insert(
            "sections".into(),
            crate::mix::report_json(&report, &mix).unwrap_or(Value::Null),
        );
        render.insert("audio_embedded".into(), json!(out.embed));
        if let Some(bytes) = out.audio_omitted {
            render.insert(
                "audio_omitted".into(),
                Value::String(self.tr(
                    "mcp-tool-audio-omitted",
                    &[
                        ("bytes", bytes.to_string()),
                        ("max", AUDIO_EMBED_LIMIT.to_string()),
                    ],
                )),
            );
        }
        if let Some(note) = out.tracks_omitted {
            render.insert("tracks_omitted".into(), Value::String(note));
        }
        if let Some(list) = out.stems {
            render.insert("stems".into(), Value::Array(list));
        }
        render
    }

    /// ステム 1 つ：WAV にし、ファイルを書くなら `out_dir` の `<name>_<トラック名>.wav` に書いて、
    /// `render.stems` の 1 項目（`track`・`path`（書いたときだけ）・`bytes`・`frames`・`stats`・`level`）を作る。
    /// 書けなければツールのエラー（`Err`）。
    fn stem_out(
        &self,
        name: &str,
        track: &str,
        samples: &[[f32; 2]],
        sample_rate: u32,
        song: &pikopiko::Song,
        level: &pikopiko::report::song::TrackLevel,
    ) -> Result<StemOut, CallToolResult> {
        let wav = pikopiko::export::wav::encode_pcm16_with_meta(samples, sample_rate, &song.meta);
        let mut entry = Map::new();
        entry.insert("track".into(), json!(track));
        if self.config.write_files {
            let path = self
                .config
                .out_dir
                .join(finish::stem_file_name(name, track));
            let path = self.write_output(path, &wav)?;
            entry.insert("path".into(), json!(path.display().to_string()));
        }
        entry.insert("bytes".into(), json!(wav.len()));
        entry.insert("frames".into(), json!(samples.len()));
        entry.insert(
            "stats".into(),
            serde_json::to_value(audio_stats(samples, sample_rate)).unwrap_or(Value::Null),
        );
        entry.insert(
            "level".into(),
            serde_json::to_value(level).unwrap_or(Value::Null),
        );
        Ok(StemOut {
            entry,
            wav: Some(wav),
        })
    }

    /// `render_mml` の `format` が `vgm`・`vgz` のとき。曲を VGM（AY-3-8912 / YM2149 の
    /// レジスタの書き込みの記録）にしてサーバーのフォルダーに書く。音は作らないので `stats` は返さない。
    /// `gzip` なら `.vgz`。VGM の機能がないビルドと、レジスタを持たない音源の曲はツールのエラー。
    #[cfg(feature = "vgm")]
    fn do_render_vgm(
        &self,
        args: &RenderArgs,
        song: &pikopiko::Song,
        check: &pikopiko::report::CheckReport,
        gzip: bool,
    ) -> CallToolResult {
        let info = pikopiko::describe(song);
        let max = self.config.max_render_secs;
        if info.duration_secs > max {
            return tool_error(self.tr(
                "mcp-tool-too-long",
                &[
                    ("secs", format!("{:.1}", info.duration_secs)),
                    ("max", format!("{max:.0}")),
                ],
            ));
        }
        let bytes = pikopiko::export::vgm::encode_vgm(song)
            .map_err(|e| self.i18n.error(&e))
            .and_then(|b| {
                if gzip {
                    finish::gzip(&b).map_err(|e| self.i18n.io_error(&e))
                } else {
                    Ok(b)
                }
            });
        let bytes = match bytes {
            Ok(b) => b,
            Err(error) => {
                return tool_error(self.tr("mcp-tool-vgm-failed", &[("error", error)]));
            }
        };
        let ext = if gzip { "vgz" } else { "vgm" };
        let name = args
            .name
            .clone()
            .unwrap_or_else(|| default_render_name(args, &[ext.as_bytes()], &[]));
        let mut render = Map::new();
        if self.config.write_files {
            let path = self.config.out_dir.join(format!("{name}.{ext}"));
            let path = match self.write_output(path, &bytes) {
                Ok(path) => path,
                Err(e) => return e,
            };
            render.insert("path".into(), json!(path.display().to_string()));
        } else {
            // ファイルを書かないときは Base64 で埋める（大きすぎればツールのエラー）
            if bytes.len() > AUDIO_EMBED_LIMIT {
                return tool_error(self.tr(
                    "mcp-tool-audio-too-big",
                    &[
                        ("bytes", bytes.len().to_string()),
                        ("max", AUDIO_EMBED_LIMIT.to_string()),
                    ],
                ));
            }
            render.insert("base64".into(), json!(base64(&bytes)));
        }
        render.insert("bytes".into(), json!(bytes.len()));
        render.insert("format".into(), json!(ext));
        render.insert("duration_secs".into(), json!(info.duration_secs));
        CallToolResult::structured(report_json(check, vec![("render", Value::Object(render))]))
    }

    /// VGM の機能がないビルド：`format` が `vgm`・`vgz` ならツールのエラー。
    #[cfg(not(feature = "vgm"))]
    fn do_render_vgm(
        &self,
        _args: &RenderArgs,
        _song: &pikopiko::Song,
        _check: &pikopiko::report::CheckReport,
        _gzip: bool,
    ) -> CallToolResult {
        tool_error(self.tr("mcp-tool-vgm-unavailable", &[]))
    }
}
