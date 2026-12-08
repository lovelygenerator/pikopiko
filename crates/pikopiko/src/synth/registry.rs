//! 音源の一覧（[`BUILTIN`]・[`ALL`]）と、一覧から音源を選んで解析・再生・書き出しする口。
//!
//! 機能で入れた音源（`sn76489`・`apu2a03`・`scc`・`dmg`・`fm4`・`pcm`・`va`・`sfx`・`sfx-hd`）は [`ALL`] に並ぶ。独自の音源を足すときは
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
use super::{SynthConfig, SynthSpec, AY_3_8912, BASIC, BUZZER, YM2149};
use crate::synth::Synth;

/// 内蔵音源の一覧。
pub const BUILTIN: &[&SynthSpec] = &[&BASIC, &AY_3_8912, &YM2149, &BUZZER];

/// 内蔵音源と、機能で入れた音源（`sn76489`・`va`・`sfx`・`sfx-hd` 機能）の一覧。
/// 並びは内蔵の 4 つの後に `sn76489`・`apu2a03`・`scc`・`dmg`・`fm4`・`pcm`・`va`・`sfx`・`sfx-hd`。機能を入れなければ [`BUILTIN`] と同じ中身。
/// [`compile`]・[`player`]・[`render`] はこの一覧を使う。独自の音源を足すときは、
/// 自分の一覧を `CompileOptions::synths` と [`create`] に渡す。
pub static ALL: &[&SynthSpec] = &[
    &BASIC,
    &AY_3_8912,
    &YM2149,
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

/// 曲が選んだ音源（[`ALL`] から探す）で鳴らす `Player` を作る。見つからなければ `basic`。
/// 音源を組み合わせた曲は、音源ごとに作って束ねる（[`create_for_song`]）。
pub fn player(song: std::sync::Arc<crate::Song>, sample_rate: u32) -> crate::Player {
    if song.has_synth_ranges() {
        let synth = create_for_song(all(), &song, sample_rate);
        return crate::Player::with_synth(song, sample_rate, synth);
    }
    match find(all(), &song.primary_synth().name) {
        Some(spec) => crate::Player::with_spec(song, sample_rate, spec),
        None => crate::Player::new(song, sample_rate),
    }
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

/// `synths` の中から `config` に合うものを作る。見つからなければ `basic` で作る。
/// 独自の音源（拡張音源 `va` など）を含む一覧で鳴らすときに使う。
pub fn create(
    synths: &[&SynthSpec],
    config: &SynthConfig,
    sample_rate: u32,
    channels: usize,
) -> Box<dyn Synth> {
    let spec = find(synths, &config.name).unwrap_or(&BASIC);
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
        let _ = match song.synth_index(t) {
            Some(i) => rack.route(i as u8),
            None => rack.skip(),
        };
    }
    for i in 0..song.synths.len() as u8 {
        let d = rack.delay_needed(i);
        if d > 0 {
            rack.set_delay_buffer(i, vec![[0.0; 2]; d + 1]);
        }
    }
    Box::new(rack)
}
