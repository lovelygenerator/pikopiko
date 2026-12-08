//! 速さの目安を測る criterion のベンチマーク：翻訳（解析と展開）・`Player::render`（音源ごと、`va` は
//! エンジンの経路ごとにも）・イベント列バイナリの `Sequencer`。`cargo bench -p pikopiko --features va,sn76489,mixer`
//!
//! 何のためにあるか：機能を足したあとに、今の値と比べて遅くなっていないかを同じ機械で確かめるため。
//! 1 回の `render` の最悪の時間は `perf_worst`（`tools/perf/run.sh`）で見る。CI では回さない。

use std::sync::Arc;

use criterion::{black_box, criterion_group, criterion_main, Criterion, Throughput};
use pikopiko::synth::{compile, player};

const RATE: u32 = 44_100;
const BLOCK: usize = 512;
/// 1 回の測定で鳴らす長さ（秒）。
const SECS: usize = 2;

#[cfg(feature = "va")]
const VA_HEAVY: &str = include_str!("../songs/va/demo_hitech_fullon_abyssal_signal_hard.mml");
/// `va` のエンジンの経路ごとの曲（どれも 2 秒以上鳴る）。エンジンの内部を作り直すときに、
/// どの経路が速く・遅くなったかを分けて見るため（重いデモ曲 1 つでは、経路ごとの差が埋もれる）。
#[cfg(feature = "va")]
const VA_PATHS: [(&str, &str); 6] = [
    // 休符だけ：音を作らない分の固定の重さ（センド・マスターの仕上げ・トラックの見回り）
    ("va_idle", "#synth va\nA t140 @1 r1 r1 r1\n"),
    // 単音：スーパーソウ 7 本＋2 つ目の発振器＋フィルターのエンベロープ
    (
        "va_mono",
        "#synth va\nA t140 @1 %osc2=1 %fenv=50 %cutoff=70 o4 l8 [c e g >c<]16\n",
    ),
    // パラフォニックの和音（8 音）：発振器だけ音ごと、フィルターは共有
    (
        "va_paraphonic",
        "#synth va\nA t140 @1 %osc2=1 o4 l2 ['c e g b >d f a >c<<'1]4\n",
    ),
    // ポリフォニック（8 音）：音ごとにエンベロープとフィルター
    (
        "va_poly",
        "#synth va\nA t140 @1 %poly=1 %osc2=1 %fenv=50 o4 l2 ['c e g b >d f a >c<<'1]4\n",
    ),
    // ドラム 4 種
    (
        "va_drums",
        "#synth va\nA t140 @5 o1 l4 [a]16\nB @8 o4 l4 [r c]8\nC @7 o5 l16 [c]64\nD @6 o4 l2 [r c]4\n",
    ),
    // 変調のソース：汎用のエンベロープ・ステップ変調・多段エンベロープ・スロット 3 つ
    (
        "va_mod_sources",
        "#synth va\nA t140 @1 %menv1_decay=20 %mod1_src=9 %mod1_dst=1 %mod1_amt=180 %step_n=4 %stp1=100 %mod2_src=11 %mod2_dst=2 %mod2_amt=60 %mseg_loop=1 %mod3_src=12 %mod3_dst=0 %mod3_amt=110 o4 l8 [c e g >c<]16\n",
    ),
];
const BASIC: &str = include_str!("../songs/basic/demo_hard_bounce.mml");
const AY: &str = "#synth ay-3-8912\nA t140 o4 l8 [c e g >c<]64\nB t140 o3 l4 [c g]64\nC t140 o5 l16 [c e g e]64\n";
#[cfg(feature = "sn76489")]
const SN: &str = "#synth sn76489\nA t140 o4 l8 [c e g >c<]64\nB t140 o3 l4 [c g]64\nC t140 o5 l16 [c e g e]64\nD t140 l8 [c r c c]32\n";

fn song(src: &str) -> Arc<pikopiko::Song> {
    let (s, d) = compile(src);
    Arc::new(s.unwrap_or_else(|| panic!("解析できない：{d:?}")))
}

/// 曲の頭から `SECS` 秒を、512 フレームずつ鳴らす。
fn render_secs(song: &Arc<pikopiko::Song>) {
    let mut p = player(song.clone(), RATE);
    let mut buf = [[0.0f32; 2]; BLOCK];
    for _ in 0..(RATE as usize * SECS / BLOCK) {
        p.render(&mut buf);
        black_box(&buf);
    }
}

fn bench_compile(c: &mut Criterion) {
    let mut g = c.benchmark_group("compile");
    g.bench_function("basic_demo", |b| b.iter(|| compile(black_box(BASIC))));
    #[cfg(feature = "va")]
    g.bench_function("va_heavy_demo", |b| b.iter(|| compile(black_box(VA_HEAVY))));
    g.finish();
}

fn bench_render(c: &mut Criterion) {
    let mut g = c.benchmark_group("render_2s");
    g.throughput(Throughput::Elements((RATE as usize * SECS) as u64));
    for (name, src) in [("basic", BASIC), ("ay", AY)] {
        let s = song(src);
        g.bench_function(name, |b| b.iter(|| render_secs(&s)));
    }
    #[cfg(feature = "sn76489")]
    {
        let s = song(SN);
        g.bench_function("sn76489", |b| b.iter(|| render_secs(&s)));
    }
    #[cfg(feature = "va")]
    {
        let s = song(VA_HEAVY);
        g.bench_function("va_heavy", |b| b.iter(|| render_secs(&s)));
        for (name, src) in VA_PATHS {
            let s = song(src);
            g.bench_function(name, |b| b.iter(|| render_secs(&s)));
        }
    }
    g.finish();
}

fn bench_sequencer(c: &mut Criterion) {
    use pikopiko::export::binary::encode;
    use pikopiko::synth::{ay_config, AY_3_8912};
    use pikopiko_runtime::binary::Sequencer;
    use pikopiko_runtime::synth::ay::{AySynth, AyVariant};
    let s = song(AY);
    let bin = encode(&s).unwrap();
    let mut g = c.benchmark_group("sequencer");
    g.throughput(Throughput::Elements((RATE as usize * SECS) as u64));
    g.bench_function("ay_2s", |b| {
        b.iter(|| {
            let mut synth = AySynth::new(ay_config(AyVariant::Ay, s.primary_synth()), RATE, 3);
            let mut seq = Sequencer::<3>::new(&bin, RATE).unwrap();
            for _ in 0..RATE as usize * SECS {
                seq.step(&mut synth);
                black_box(pikopiko_runtime::Synth::next(&mut synth, u32::MAX));
            }
        })
    });
    let _ = AY_3_8912;
    g.finish();
}

/// ミキサーで曲 32 本を同時に混ぜる（目標は実時間の 10 倍以上）。内蔵の `basic` の曲を
/// ループで 32 本鳴らし、出力のバッファを 512 フレームずつ `process_stereo` で `SECS` 秒分作る。
#[cfg(feature = "mixer")]
fn bench_mixer(c: &mut Criterion) {
    let s = song(BASIC);
    let mut g = c.benchmark_group("mixer_2s");
    g.throughput(Throughput::Elements((RATE as usize * SECS) as u64));
    for n in [8usize, 32] {
        g.bench_function(format!("basic_x{n}"), |b| {
            let (mut handle, mut mixer) = pikopiko::mixer::mixer(RATE);
            for _ in 0..n {
                handle.play_looped(s.clone()).unwrap();
            }
            let mut buf = [[0.0f32; 2]; BLOCK];
            b.iter(|| {
                for _ in 0..(RATE as usize * SECS / BLOCK) {
                    mixer.process_stereo(&mut buf);
                    black_box(&buf);
                }
            })
        });
    }
    g.finish();
}

#[cfg(feature = "mixer")]
criterion_group!(
    benches,
    bench_compile,
    bench_render,
    bench_sequencer,
    bench_mixer
);
#[cfg(not(feature = "mixer"))]
criterion_group!(benches, bench_compile, bench_render, bench_sequencer);
criterion_main!(benches);
