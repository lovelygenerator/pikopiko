//! 音源の一覧（[`BUILTIN`]・[`ALL`]）と、一覧から音源を選んで解析・再生・書き出しする口。
//!
//! 機能で入れた音源（`sn76489`・`apu2a03`・`scc`・`dmg`・`fm4`・`pcm`・`va`・`sfx`・`sfx-hd`・`voice`）は [`ALL`] に並ぶ。独自の音源を足すときは
//! 自分の一覧を `CompileOptions::synths` と [`create`] に渡す。

#[cfg(feature = "apu2a03")]
use super::apu2a03;
#[cfg(feature = "dmg")]
use super::dmg;
#[cfg(feature = "fm4")]
use super::fm4;
#[cfg(feature = "pcm")]
use super::pcm;
#[cfg(feature = "scc")]
use super::scc;
#[cfg(feature = "sfx")]
use super::sfx;
#[cfg(feature = "sfx-hd")]
use super::sfx_hd;
#[cfg(feature = "sn76489")]
use super::sn76489;
#[cfg(feature = "va")]
use super::va;
#[cfg(feature = "voice")]
use super::voice;
#[cfg(feature = "basic")]
use super::BASIC;
#[cfg(feature = "buzzer")]
use super::BUZZER;
use super::{SynthConfig, SynthSpec};
#[cfg(feature = "ay")]
use super::{AY_3_8912, YM2149};
use crate::synth::Synth;

/// 内蔵音源の一覧：既定の機能 `basic`・`ay`（`ay-3-8912`・`ym2149`）・`buzzer` で入る音源。
///
/// `default-features = false` で外すと、一覧にも翻訳にも出てこない（使わない音源をバイナリに入れないため）。
/// `#synth` のない曲は、一覧に `basic` があれば `basic`、なければ一覧の先頭の音源で鳴る（[`default_of`]）。
pub const BUILTIN: &[&SynthSpec] = &[
    #[cfg(feature = "basic")]
    &BASIC,
    #[cfg(feature = "ay")]
    &AY_3_8912,
    #[cfg(feature = "ay")]
    &YM2149,
    #[cfg(feature = "buzzer")]
    &BUZZER,
];

/// 内蔵音源と、機能で入れた音源（`sn76489`・`va`・`sfx`・`sfx-hd` 機能）の一覧。
/// 並びは内蔵の音源（`basic`・`ay-3-8912`・`ym2149`・`buzzer`。入っているものだけ）の後に `sn76489`・`apu2a03`・`scc`・`dmg`・`fm4`・`pcm`・`va`・`sfx`・`sfx-hd`・`voice`。機能を入れなければ [`BUILTIN`] と同じ中身。
/// [`compile`]・[`player`]・[`render`] はこの一覧を使う。独自の音源を足すときは、
/// 自分の一覧を `CompileOptions::synths` と [`create`] に渡す。
pub static ALL: &[&SynthSpec] = &[
    #[cfg(feature = "basic")]
    &BASIC,
    #[cfg(feature = "ay")]
    &AY_3_8912,
    #[cfg(feature = "ay")]
    &YM2149,
    #[cfg(feature = "buzzer")]
    &BUZZER,
    #[cfg(feature = "sn76489")]
    &sn76489::SN76489,
    #[cfg(feature = "apu2a03")]
    &apu2a03::APU_2A03,
    #[cfg(feature = "scc")]
    &scc::SCC,
    #[cfg(feature = "dmg")]
    &dmg::DMG,
    #[cfg(feature = "fm4")]
    &fm4::FM4,
    #[cfg(feature = "pcm")]
    &pcm::PCM,
    #[cfg(feature = "va")]
    &va::VA,
    #[cfg(feature = "sfx")]
    &sfx::SFX,
    #[cfg(feature = "sfx-hd")]
    &sfx_hd::SFX_HD,
    #[cfg(feature = "voice")]
    &voice::VOICE,
];

static FROZEN: std::sync::OnceLock<&'static [&'static SynthSpec]> = std::sync::OnceLock::new();

/// 一覧（[`all`]）がもう使われはじめたか（そのあとは派生音源を登録できない）。
pub(super) fn frozen() -> bool {
    FROZEN.get().is_some()
}

/// [`ALL`] に、定義から登録した派生音源（[`crate::synth::derived::register`]）を足した一覧。
/// 派生音源がなければ [`ALL`] と同じ。最初に呼んだ時点で固まる（そのあとの登録は誤り）。
/// [`compile`]・[`player`]・[`render`] と、CLI・MCP はこの一覧を使う。
pub fn all() -> &'static [&'static SynthSpec] {
    FROZEN.get_or_init(|| {
        let extra = super::derived::EXTRA
            .lock()
            .map(|e| e.clone())
            .unwrap_or_default();
        if extra.is_empty() {
            ALL
        } else {
            let mut v = ALL.to_vec();
            v.extend(extra);
            Box::leak(v.into_boxed_slice())
        }
    })
}

/// [`all`] の音源を選べる設定（`CompileOptions::synths` に [`all`] を入れたもの）。
pub fn options() -> crate::CompileOptions<'static> {
    crate::CompileOptions {
        synths: all(),
        ..crate::CompileOptions::default()
    }
}

/// [`ALL`] の音源を選べる設定で、MML を解析・展開する。エラーがあれば曲は `None`。
pub fn compile(src: &str) -> (Option<crate::Song>, Vec<crate::Diagnostic>) {
    crate::compile_with(src, &options())
}

/// Creates a [`Player`](crate::Player) for the song from the synths in `synths` (`basic` for a synth not in the list; check with [`missing_synths`]).
///
/// 曲が選んだ音源を `synths` から探して鳴らす `Player` を作る（翻訳の [`crate::CompileOptions::synths`] と同じ一覧を渡す）。
/// 見つからない音源は `basic`（`basic` 機能を外したときは音を出さない代わりの音源）で鳴らすので、黙って違う音にしたくなければ先に [`missing_synths`] で確かめる。
/// 音源を組み合わせた曲は、音源ごとに作って束ねる（[`create_for_song`]）。
pub fn player_with(
    synths: &[&SynthSpec],
    song: std::sync::Arc<crate::Song>,
    sample_rate: u32,
) -> crate::Player {
    if song.has_synth_ranges() {
        let synth = create_for_song(synths, &song, sample_rate);
        return crate::Player::with_synth(song, sample_rate, synth);
    }
    let spec = find(synths, &song.primary_synth().name).unwrap_or(super::basic::FALLBACK);
    crate::Player::with_spec(song, sample_rate, spec)
}

/// Names of the synths the song uses that are not in `synths` (empty when every synth is found).
///
/// 曲が使う音源（[`crate::Song::synths`]）のうち、`synths` にないものの名前（書いた順、重複なし）。空なら全部ある。
/// [`player_with`]・[`create`] は見つからない音源を `basic` で鳴らすので、翻訳と再生で一覧がずれたことに気づくための口。
pub fn missing_synths(synths: &[&SynthSpec], song: &crate::Song) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in &song.synths {
        if find(synths, &c.name).is_none() && !out.contains(&c.name) {
            out.push(c.name.clone());
        }
    }
    out
}

/// Creates a [`Player`](crate::Player) that plays the song with the synths it chose (looked up in [`ALL`]; `basic` if not found).
///
/// 曲が選んだ音源（[`ALL`] から探す）で鳴らす `Player` を作る。見つからなければ `basic`。
/// 音源を組み合わせた曲は、音源ごとに作って束ねる（[`create_for_song`]）。一覧を [`ALL`] にした [`player_with`]。
pub fn player(song: std::sync::Arc<crate::Song>, sample_rate: u32) -> crate::Player {
    player_with(all(), song, sample_rate)
}

/// 曲全体を、曲が選んだ音源（[`ALL`] から探す）で事前レンダリングする。`loops` 回ループ点へ
/// 戻る（0 なら 1 回だけ）。曲の終わりの後の余韻（`Synth::tail_frames`）まで含む。
pub fn render(song: &crate::Song, sample_rate: u32, loops: u32) -> Vec<[f32; 2]> {
    let synth = create_for_song(all(), song, sample_rate);
    crate::render_to_vec_looped_with(song, sample_rate, synth, loops)
}

/// 名前（別名を含む）で音源を探す。
pub fn find<'a>(synths: &[&'a SynthSpec], name: &str) -> Option<&'a SynthSpec> {
    synths.iter().copied().find(|c| c.matches(name))
}

/// 内蔵音源から `config` に合うものを作る。見つからなければ `basic` で作る。
pub fn create_builtin(config: &SynthConfig, sample_rate: u32, channels: usize) -> Box<dyn Synth> {
    create(BUILTIN, config, sample_rate, channels)
}

/// The synth a song without `#synth` uses: `basic` if the list has it, otherwise the first synth of the list.
///
/// `#synth` のない曲で使う音源：一覧に `basic` があれば `basic`、なければ一覧の先頭。一覧が空なら `None`。
/// 翻訳・入力補助・言語サービスが同じ答えを出すよう、決め方はここ 1 か所に置く（`basic` 機能を外した
/// ビルドでも、絞った一覧でも、同じ規則で決まる）。
pub fn default_of<'a>(synths: &[&'a SynthSpec]) -> Option<&'a SynthSpec> {
    synths
        .iter()
        .copied()
        .find(|s| s.name == "basic")
        .or_else(|| synths.first().copied())
}

/// `synths` の中から `config` に合うものを作る。見つからなければ `basic` で作る（`basic` 機能を外したときは
/// 音を出さない代わりの音源）。
/// 独自の音源（拡張音源 `va` など）を含む一覧で鳴らすときに使う。
pub fn create(
    synths: &[&SynthSpec],
    config: &SynthConfig,
    sample_rate: u32,
    channels: usize,
) -> Box<dyn Synth> {
    let spec = find(synths, &config.name).unwrap_or(super::basic::FALLBACK);
    (spec.create)(config, sample_rate, channels)
}

/// 曲の音源の実体を `synths` から作る（見つからない音源は `basic`）。
///
/// 音源が 1 つの曲は [`create`] と同じ（チャンネルの数は曲のトラックの数）。音源を組み合わせた曲は、
/// 音源ごとにその音源のトラックの数だけチャンネルを持つ実体を作り、音源の束
/// （[`pikopiko_runtime::rack::Rack`]）にまとめる。トラックは [`crate::Song::track_synths`] の順に
/// 割り当て、どの音源にも属さないトラックは飛ばす。音源ごとの遅れの違いは、ここで確保した場所で
/// そろえる（鳴らしている間は確保しない）。
pub fn create_for_song(
    synths: &[&SynthSpec],
    song: &crate::Song,
    sample_rate: u32,
) -> Box<dyn Synth> {
    use pikopiko_runtime::rack::Rack;
    if !song.has_synth_ranges() {
        return create(synths, song.primary_synth(), sample_rate, song.tracks.len());
    }
    let mut rack: Rack<Box<dyn Synth>, Vec<[f32; 2]>> = Rack::new();
    for (i, config) in song.synths.iter().enumerate() {
        let channels = song.synth_tracks(i).len().max(1);
        // 音源の数は翻訳が 4 つまでに止めるので、ここでは足りなくならない
        let _ = rack.push(create(synths, config, sample_rate, channels));
    }
    for t in 0..song.tracks.len() {
        // チャンネルの数は音源ごとのトラックの数で作ったので、割り当ては足りなくならない
        // （曲全体のミキサーのトラックは、どの音源にも属さないので飛ばす）
        let _ = match song.synth_index(t) {
            Some(i) => rack.route(i as u8),
            None => rack.skip(),
        };
    }
    // PC では曲全体のミキサーで包む（音源をまたぐバス・出口と、足した後のリミッター）
    #[cfg(track_mixer)]
    {
        let specs: Vec<&SynthSpec> = song
            .synths
            .iter()
            .map(|c| find(synths, &c.name).unwrap_or(super::basic::FALLBACK))
            .collect();
        let mix_tracks: Vec<usize> = (0..song.tracks.len())
            .filter(|&t| song.is_mix_track(t))
            .collect();
        Box::new(super::songmix::SongMix::new(
            rack,
            &specs,
            song.tracks.len(),
            &mix_tracks,
            sample_rate,
        ))
    }
    #[cfg(not(track_mixer))]
    {
        for i in 0..song.synths.len() as u8 {
            let d = rack.delay_needed(i);
            if d > 0 {
                rack.set_delay_buffer(i, vec![[0.0; 2]; d + 1]);
            }
        }
        Box::new(rack)
    }
}
