//! 書き出す音の仕上げ：最後のフェードアウトと、目標のラウドネス（LUFS）へのゲイン、トラックごとの音（ステム）。
//!
//! コマンドラインの `render`（`--fade`・`--lufs`・`--stems`・`--report`）と MCP の `render_mml`（`fade`・`lufs`・
//! `stems`・トラックごとの数値）が同じ計算を使うための部品（どちらも曲のイベントは変えず、書き出すサンプル列に
//! かける）。2 か所に別々に書くと、同じ曲で音や数値がずれうるので、ここにまとめる。`cli` か `mcp` の機能で入る。
//!
//! ステム（[`render_stem`]）は、そのトラックだけを鳴らして（ソロ）、曲全体と同じマスターの処理を通した音。
//! マスターの処理（コンプ・リミッターなど）は非線形なので、ステムを足した音は曲全体の音と一致しない。
//! ショットは、そのトラックの音源の一部として鳴る。バスへ送ったトラックは送り先のエフェクトも通し、バスのステムは
//! 送ってくるトラックをまとめた音になる（再生役のソロと同じ）。
//!
//! ラウドネスは `pikopiko-visualizer` の `Loudness`（ITU-R BS.1770 の K 特性とゲートつきの統合ラウドネス）で測る。
//! ゲインはリミッターではない（波形の形は変えない）：かけた結果、最大値が -1 dBFS を超えるときは、そこで止める。

/// 最後の `secs` 秒をコサイン形の曲線で小さくして、最後を無音にする。曲が `secs` より短ければ、
/// 曲の長さ全体にかける。
pub fn fade_out(samples: &mut [[f32; 2]], rate: u32, secs: f64) {
    let len = ((secs * rate as f64) as usize).min(samples.len());
    if len == 0 {
        return;
    }
    let start = samples.len() - len;
    for (i, frame) in samples[start..].iter_mut().enumerate() {
        let x = (i as f64 + 1.0) / len as f64;
        let gain = (x * std::f64::consts::FRAC_PI_2).cos() as f32;
        frame[0] *= gain;
        frame[1] *= gain;
    }
}

/// `--lufs` のゲインを掛けたあとの最大値の上限（-1 dBFS）。これを超えるなら、ゲインを抑える。
const LUFS_PEAK_CEILING: f32 = 0.891_250_9;

/// `--lufs` で掛けるゲインと、その決まり方。
pub struct LufsGain {
    /// 測った統合ラウドネス（LUFS）。
    pub measured: f32,
    /// 掛ける倍率（振幅）。
    pub gain: f32,
    /// 最大値の上限で、目標までは上げなかった（または下げなかった）か。
    pub limited: bool,
}

/// `samples` の統合ラウドネス（LUFS）。無音などで測れなければ `None`。
pub fn integrated_loudness(samples: &[[f32; 2]], rate: u32) -> Option<f32> {
    // 左右に分けて少しずつ渡す（曲全体の写しを作らない。測定器は出た順に渡せば何回に分けても同じ値になる）
    const CHUNK: usize = 4096;
    let (mut left, mut right) = ([0.0f32; CHUNK], [0.0f32; CHUNK]);
    let mut meter = pikopiko_visualizer::Loudness::new(rate);
    for block in samples.chunks(CHUNK) {
        for ((l, r), f) in left.iter_mut().zip(right.iter_mut()).zip(block) {
            (*l, *r) = (f[0], f[1]);
        }
        meter.process(&left[..block.len()], &right[..block.len()]);
    }
    let measured = meter.levels().integrated;
    measured.is_finite().then_some(measured)
}

/// `samples` の統合ラウドネスを測り、`target`（LUFS）にする倍率を求める。最大値が上限を超えるときは
/// 倍率を抑える。無音（測れない）なら `None`。
pub fn loudness_gain(samples: &[[f32; 2]], rate: u32, target: f64) -> Option<LufsGain> {
    let measured = integrated_loudness(samples, rate)?;
    let mut gain = 10f64.powf((target - measured as f64) / 20.0) as f32;
    let peak = samples
        .iter()
        .flat_map(|f| f.iter())
        .fold(0.0f32, |m, x| m.max(x.abs()));
    let mut limited = false;
    if peak > 0.0 && peak * gain > LUFS_PEAK_CEILING {
        gain = LUFS_PEAK_CEILING / peak;
        limited = true;
    }
    Some(LufsGain {
        measured,
        gain,
        limited,
    })
}

/// 全サンプルに倍率を掛ける。
pub fn apply_gain(samples: &mut [[f32; 2]], gain: f32) {
    for frame in samples {
        frame[0] *= gain;
        frame[1] *= gain;
    }
}

/// 書き出す音の作り方：サンプルレート・ループ点へ戻る回数・出力の EQ・最後のフェード。
///
/// 曲全体（[`render`] の `solo` が `None`）とステム（[`render_stem`]）を同じ設定で作るためにまとめた値。
/// ラウドネスのゲイン（[`loudness_gain`]）は曲全体の音を測って決めるので、ここには入れず、ステムには
/// 曲全体と同じ倍率を後から掛ける。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct RenderSettings {
    /// サンプルレート（Hz）。
    pub rate: u32,
    /// ループ点へ戻る回数。`None` ならループしない（`Some(0)` とは鳴らし方の命令が違うが、音は同じ）。
    pub loops: Option<u32>,
    /// 書き出す前にかける出力の EQ（`rate` で係数を作ったもの）。`None` なら補正なし。
    pub eq: Option<pikopiko::runtime::output::EqSettings>,
    /// 最後にフェードアウトする長さ（秒）。`None` ならフェードなし。
    pub fade: Option<f64>,
}

impl Default for RenderSettings {
    fn default() -> Self {
        RenderSettings {
            rate: 44_100,
            loops: None,
            eq: None,
            fade: None,
        }
    }
}

pikopiko::runtime::with_setters!(impl RenderSettings {
    with_rate => rate: u32,
    with_loops => loops: Option<u32>,
    with_eq => eq: Option<pikopiko::runtime::output::EqSettings>,
    with_fade => fade: Option<f64>,
});

/// 曲を書き出す音にする（`solo` ならそのトラックだけを鳴らす）。出力の EQ とフェードもここでかける
/// （順は EQ → フェード。ラウドネスは使う側が曲全体を測って後から掛ける）。
pub fn render(song: &pikopiko::Song, s: &RenderSettings, solo: Option<u8>) -> Vec<[f32; 2]> {
    use pikopiko::Command;
    let synth = pikopiko::synth::create_for_song(pikopiko::synth::all(), song, s.rate);
    let mut samples = match solo {
        None => pikopiko::render_to_vec_looped_with(song, s.rate, synth, s.loops.unwrap_or(0)),
        Some(track) => {
            let mut p =
                pikopiko::Player::with_synth(std::sync::Arc::new(song.clone()), s.rate, synth);
            p.handle(Command::SetSolo(Some(track)));
            if let Some(n) = s.loops {
                p.handle(Command::SetLooping(true));
                p.handle(Command::SetLoopLimit(Some(n)));
            }
            let mut out = Vec::new();
            let mut buf = [[0.0f32; 2]; 1024];
            while !p.is_finished() {
                let n = p.render_counted(&mut buf);
                out.extend_from_slice(&buf[..n]);
            }
            out
        }
    };
    if let Some(eq) = s.eq {
        pikopiko::runtime::output::OutputEq::new(eq).process_block(&mut samples);
    }
    if let Some(secs) = s.fade {
        fade_out(&mut samples, s.rate, secs);
    }
    samples
}

/// ステムを作るトラック（番号と名前）を、番号の順に返す。イベントのないトラック（名前を飛ばして書いたときに
/// 入る空のトラック）は含めない（無音のファイルを作らないため）。層の隠れたトラック（`A:2`）も含めない
/// （層の音は親のトラックのステムに入っている）。
pub fn stem_tracks(song: &pikopiko::Song) -> Vec<(u8, &str)> {
    song.tracks
        .iter()
        .enumerate()
        .filter(|(i, _)| song.layer_parent(*i).is_none())
        .filter(|(i, _)| song.events.iter().any(|e| usize::from(e.track) == *i))
        .map(|(i, name)| (i as u8, name.as_str()))
        .collect()
}

/// 1 つのトラックのステム：そのトラックだけを鳴らした音に、曲全体と同じラウドネスの倍率 `gain`
/// （[`loudness_gain`] の結果。`None` なら掛けない）を掛けたもの。長さは曲全体と同じ。
pub fn render_stem(
    song: &pikopiko::Song,
    s: &RenderSettings,
    track: u8,
    gain: Option<f32>,
) -> Vec<[f32; 2]> {
    let mut samples = render(song, s, Some(track));
    if let Some(g) = gain {
        apply_gain(&mut samples, g);
    }
    samples
}

/// トラックごとのステム（[`render_stem`]）を作り、1 本ずつ `f`（トラックの名前・音）に渡して、結果を
/// [`stem_tracks`] の順に返す。
///
/// トラックの数だけ曲を書き出し直すので、使える CPU の数だけ並べて進める。音は `f` が終わると捨てる
/// （長い曲の全部のトラックを同時に持たない）。
pub fn map_stems<T: Send>(
    song: &pikopiko::Song,
    s: &RenderSettings,
    gain: Option<f32>,
    f: impl Fn(&str, &[[f32; 2]]) -> T + Sync,
) -> Vec<T> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let tracks = stem_tracks(song);
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        while let Some((i, &(track, name))) = {
            let i = next.fetch_add(1, Ordering::Relaxed);
            tracks.get(i).map(|t| (i, t))
        } {
            done.push((i, f(name, &render_stem(song, s, track, gain))));
        }
        done
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mut done: Vec<(usize, T)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.min(tracks.len()))
            .map(|_| scope.spawn(work))
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("ステムの書き出しが途中で落ちた"))
            .collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, t)| t).collect()
}

/// トラックごとの数値（そのトラックだけを鳴らして測ったもの。`render --report` の `tracks`）を、
/// [`stem_tracks`] の順に返す。音はステムと同じ（[`render_stem`]）。
pub fn track_levels(
    song: &pikopiko::Song,
    s: &RenderSettings,
    gain: Option<f32>,
) -> Vec<pikopiko::report::song::TrackLevel> {
    map_stems(song, s, gain, |name, samples| {
        pikopiko::report::song::track_level(name, samples, s.rate)
    })
}

/// ステムのファイル名：`<prefix>_<トラック名>.wav`。トラック名の英数字・`-`・`_` 以外は `_` にする。
///
/// トラック名は `A`〜`Z` と、バス・出口の隠れたトラックの `#名前`（名前は小文字・数字・`_`）だけなので、
/// どれも ASCII のファイル名になる（`#` は `_` になる）。念のため ASCII の外の文字も `_` にして、
/// どの OS でもそのまま使える名前に保つ。
pub fn stem_file_name(prefix: &str, track: &str) -> String {
    let safe: String = track
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{prefix}_{safe}.wav")
}

/// `check --peak`・`check_mml` の `peak` で書き出すサンプルレート。音割れの判定はこの値で書き出した音で行う
/// （CLI と MCP で同じ曲なら同じ警告になるよう、ここで 1 つに決める）。
pub const PEAK_CHECK_RATE: u32 = 44_100;

/// 曲を [`PEAK_CHECK_RATE`] で書き出し、音割れしている（しそうな）区間の警告（W0124）を返す。
///
/// コマンドラインの `check --peak` と MCP の `check_mml`（`peak`）が使う。どちらも検査の診断に足して報告する。
/// 音源は全部の音源の一覧（定義ファイルの音源を含む）から曲に合わせて作る。判定そのものは
/// `pikopiko::report::song::peak_warnings`。
pub fn peak_warnings(song: &pikopiko::Song) -> Vec<pikopiko::Diagnostic> {
    let synth = pikopiko::synth::create_for_song(pikopiko::synth::all(), song, PEAK_CHECK_RATE);
    let samples = pikopiko::render_to_vec_with(song, PEAK_CHECK_RATE, synth);
    pikopiko::report::song::peak_warnings(song, &samples, PEAK_CHECK_RATE)
}

/// `.vgz`（gzip にした VGM）のバイト列にする（最大の圧縮）。
///
/// コマンドラインの `render -o 曲.vgz`（`--vgm-gzip`）と MCP の `render_mml`（`format` が `vgz`）が同じバイト列を
/// 書くための部品（圧縮の設定がずれると、同じ曲でファイルが変わる）。VGM そのものは
/// `pikopiko::export::vgm::encode_vgm` で作る。
#[cfg(feature = "vgm")]
pub fn gzip(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    use std::io::Write;
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    enc.write_all(bytes).and_then(|()| enc.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stem_file_names_are_ascii() {
        assert_eq!(stem_file_name("song", "A"), "song_A.wav");
        assert_eq!(stem_file_name("song", "#drums"), "song__drums.wav");
        assert_eq!(stem_file_name("x", "é/b"), "x___b.wav");
    }

    #[test]
    fn stem_tracks_skip_empty_tracks() {
        let song = pikopiko::compile("A c\nC e").unwrap();
        let names: Vec<_> = stem_tracks(&song).into_iter().map(|t| t.1).collect();
        assert_eq!(names, ["A", "C"]);
    }
}
