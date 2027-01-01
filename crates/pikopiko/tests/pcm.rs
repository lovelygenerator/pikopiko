//! `pcm` 音源：`#sample` の録音の変換と `Player` の音、`@n` でのスロットの選び方と警告、音程、
//! `#synth` のオプションと上限、決定性、確保しないこと、`fm4` との組み合わせ。
#![cfg(feature = "pcm")]

#[path = "support/sound_hash.rs"]
mod sound_hash;
use sound_hash::hash;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pikopiko::compiler::include::Files;
use pikopiko::export::binary::encode;
use pikopiko::synth::pcm::{bank_bytes, bank_for, rate, Bank, PcmSynth};
use pikopiko::synth::player;
use pikopiko::{CompileOptions, Song};
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::kit::testing::{allocations, Counting};

#[global_allocator]
static A: Counting = Counting;

const SR: u32 = 48_000;

/// 録音の WAV を置く一時フォルダー（テストごとに別）。
fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pikopiko-pcm-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// 減衰する三角波（`hz`、0.2 秒、44.1kHz）の WAV を書く。機種によらず同じ中身にするため、三角関数を
/// 使わず整数の位置から作る。
fn write_hit(d: &Path, file: &str, hz: u32) {
    let n = 8_820u32;
    let pcm: Vec<[f32; 2]> = (0..n)
        .map(|i| {
            // 1 周期の中の位置（0〜44099）から三角波
            let ph = (i * hz) % 44_100;
            let tri = if ph < 22_050 { ph } else { 44_100 - ph } as f32 / 11_025.0 - 1.0;
            let v = 0.9 * tri * (n - i) as f32 / n as f32;
            [v, v]
        })
        .collect();
    std::fs::write(
        d.join(file),
        pikopiko::export::wav::encode_pcm16(&pcm, 44_100),
    )
    .unwrap();
}

fn compile(src: &str, d: &Path) -> (Option<Song>, Vec<&'static str>) {
    let files = Files::new(d);
    let opts = CompileOptions::default()
        .with_synths(pikopiko::synth::ALL)
        .with_include(Some(&files));
    let (song, diags) = pikopiko::compile_with(src, &opts);
    (song, diags.iter().map(|d| d.code).collect())
}

fn render(song: &Arc<Song>) -> Vec<[f32; 2]> {
    let mut p = player(song.clone(), SR);
    let mut out = Vec::new();
    let mut buf = [[0.0f32; 2]; 512];
    while !p.is_finished() && out.len() < SR as usize * 80 {
        p.render(&mut buf);
        out.extend_from_slice(&buf);
    }
    out
}

fn peak(pcm: &[[f32; 2]]) -> f32 {
    pcm.iter().map(|f| f[0].abs()).fold(0.0, f32::max)
}

const SONG: &str = "#synth pcm\n#sample 0 \"kick.wav\" 60\n#sample 1 \"hat.wav\"\nA t150 l8 [@0 c @1 c @0 c c @1 c]2\nB t150 @1 l16 r8 [c c >c< c]4";

#[test]
fn the_player_plays_the_converted_bank() {
    let d = dir("bank");
    write_hit(&d, "kick.wav", 60);
    write_hit(&d, "hat.wav", 3000);
    let (song, codes) = compile(SONG, &d);
    assert!(codes.is_empty(), "{codes:?}");
    let song = Arc::new(song.unwrap());
    let cfg = song.primary_synth();
    // 録音の表：16kHz にして 0.2 秒 = 3200 サンプル
    let bank = bank_bytes(&cfg.samples, rate(cfg));
    let b = Bank::parse(&bank).unwrap();
    assert_eq!(b.rate, 16_000);
    assert_eq!(b.slots[0].unwrap().len, 3_200);
    assert_eq!(b.slots[1].unwrap().root, 60);
    assert!(b.slots[2].is_none());
    // `Player` の音は、同じ表で音源を直接鳴らした音と同じ（ミキサーを使わない曲は包む前と同じ）
    let got = render(&song);
    assert!(peak(&got) > 0.2);
    let synth = PcmSynth::new(bank, SR, song.tracks.len()).unwrap();
    let want = pikopiko::render_to_vec_looped_with(&song, SR, Box::new(synth), 0);
    assert_eq!(&got[..want.len()], &want[..]);
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn rate_option_changes_the_bank_size() {
    let d = dir("rate");
    write_hit(&d, "kick.wav", 60);
    let (song, codes) = compile("#synth pcm rate=8000\n#sample 0 \"kick.wav\"\nA c", &d);
    assert!(codes.is_empty(), "{codes:?}");
    let song = song.unwrap();
    let cfg = song.primary_synth();
    let b = Bank::parse(&bank_bytes(&cfg.samples, rate(cfg))).unwrap();
    assert_eq!((b.rate, b.slots[0].unwrap().len), (8_000, 1_600));
    assert_eq!(compile("#synth pcm rate=7000\nA c", &d).1, ["E0502"]);
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn empty_slot_warns_and_is_silent() {
    let d = dir("empty");
    write_hit(&d, "kick.wav", 60);
    let (song, codes) = compile("#synth pcm\n#sample 0 \"kick.wav\"\nA @3 c4 @3 c4", &d);
    assert_eq!(codes, ["W0115"]);
    assert_eq!(peak(&render(&Arc::new(song.unwrap()))), 0.0);
    // チャンネルは 4 つまで
    assert!(compile("#synth pcm\nA c\nB c\nC c\nD c\nE c", &d)
        .1
        .contains(&"E0503"));
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn higher_keys_play_faster() {
    let d = dir("pitch");
    write_hit(&d, "kick.wav", 200);
    let len = |note: &str| {
        let (song, _) = compile(
            &format!("#synth pcm\n#sample 0 \"kick.wav\"\nA t60 {note}1"),
            &d,
        );
        let pcm = render(&Arc::new(song.unwrap()));
        pcm.iter().rposition(|f| f[0] != 0.0).unwrap()
    };
    let root = len("o4 c");
    let up = len("o5 c");
    // 1 オクターブ上は半分の長さ（録音の 0.2 秒が 0.1 秒）
    assert!((root as i64 - 2 * up as i64).abs() < 20, "{root} {up}");
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn same_samples_on_every_machine_and_no_allocation() {
    let d = dir("hash");
    write_hit(&d, "kick.wav", 60);
    write_hit(&d, "hat.wav", 3000);
    let song = Arc::new(compile(SONG, &d).0.unwrap());
    let pcm = render(&song);
    assert_eq!(hash(&pcm), EXPECTED, "len {}", pcm.len());
    let mut p = player(song, SR);
    let mut buf = [[0.0f32; 2]; 512];
    p.render(&mut buf);
    let n = allocations(|| {
        for _ in 0..50 {
            p.render(&mut buf);
        }
    });
    assert_eq!(n, 0);
    std::fs::remove_dir_all(&d).ok();
}

/// [`SONG`] の音のハッシュ。音を意図して変えたら更新する。
const EXPECTED: u64 = 11376635501135615729;

#[cfg(feature = "fm4")]
#[test]
fn drums_next_to_fm4() {
    let d = dir("combo");
    write_hit(&d, "kick.wav", 60);
    let src = "#synth fm4 A-B\n#synth pcm C-D\n#sample 0 \"kick.wav\"\nA t140 @2 o2 l8 [c c >c< c]2\nC t140 @0 l4 [c c c c]2";
    let (song, codes) = compile(src, &d);
    assert!(codes.is_empty(), "{codes:?}");
    let song = Arc::new(song.unwrap());
    assert_eq!(song.synths.len(), 2);
    assert!(peak(&render(&song)) > 0.1);
    std::fs::remove_dir_all(&d).ok();
}

/// 録音をイベント列バイナリに埋め込み、`Sequencer` がバイナリの中身を借りた音源で鳴らした音は、
/// `Player` とサンプル単位で同じ。
#[test]
fn binary_embeds_the_bank_and_matches_the_player() {
    let d = dir("binary");
    write_hit(&d, "kick.wav", 60);
    write_hit(&d, "hat.wav", 3000);
    let song = compile(SONG, &d).0.unwrap();
    let bin = encode(&song).unwrap();
    let mut seq = Sequencer::<4>::new(&bin, SR).unwrap();
    let cfg = song.primary_synth();
    let bank = bank_bytes(&cfg.samples, rate(cfg));
    assert_eq!(seq.header().pcm_bank as usize, bank.len());
    assert_eq!(seq.pcm_bank(), Some(&bank[..]));
    // バイナリの中身を借りる（コピーしない）
    let mut synth = PcmSynth::new(seq.pcm_bank().unwrap(), SR, song.tracks.len()).unwrap();
    let mut p = player(Arc::new(song.clone()), SR);
    let mut i = 0;
    while !p.is_finished() {
        let mut want = [[0.0f32; 2]; 1];
        p.render(&mut want);
        seq.step(&mut synth);
        assert_eq!(
            pikopiko::Synth::next(&mut synth, u32::MAX),
            want[0],
            "フレーム {i}"
        );
        i += 1;
    }
    assert!(i > SR as usize);
    // 録音のない曲は表を持たない
    let plain = encode(&compile("#synth pcm\nA c", &d).0.unwrap()).unwrap();
    let seq = Sequencer::<4>::new(&plain, SR).unwrap();
    assert_eq!((seq.header().pcm_bank, seq.pcm_bank()), (0, None));
    std::fs::remove_dir_all(&d).ok();
}

/// `format=adpcm`：録音の表は約半分になり、イベント列バイナリでも `Player` と同じ音、音は 8 ビットの
/// PCM とほぼ同じ（4 ビットの量子化の分だけ違う）。
#[test]
fn adpcm_halves_the_bank_and_matches_the_player() {
    let d = dir("adpcm");
    write_hit(&d, "kick.wav", 60);
    write_hit(&d, "hat.wav", 3000);
    let pcm8 = compile(SONG, &d).0.unwrap();
    let src = SONG.replace("#synth pcm", "#synth pcm format=adpcm");
    let (song, codes) = compile(&src, &d);
    assert!(codes.is_empty(), "{codes:?}");
    let song = song.unwrap();
    let small = bank_for(song.primary_synth());
    let large = bank_for(pcm8.primary_synth());
    assert_eq!(large, bank_bytes(&pcm8.primary_synth().samples, 16_000));
    let b = Bank::parse(&small).unwrap();
    assert!(b.slots[0].unwrap().adpcm && b.slots[1].unwrap().adpcm);
    assert_eq!(b.slots[0].unwrap().len, 3_200);
    assert!(
        small.len() * 2 < large.len() + 64,
        "{} {}",
        small.len(),
        large.len()
    );
    // 音は 8 ビットの PCM とほぼ同じ（差の大きさ（二乗平均）が音の 1 割未満。ADPCM は鳴り始めの
    // 数サンプルで刻みが育つまで追いつかないので、1 サンプルの差では比べない）
    let a = render(&Arc::new(song.clone()));
    let p = render(&Arc::new(pcm8));
    assert_eq!(a.len(), p.len());
    let rms = |f: &dyn Fn(usize) -> f32| {
        ((0..a.len()).map(|i| f64::from(f(i)).powi(2)).sum::<f64>() / a.len() as f64).sqrt()
    };
    let diff = rms(&|i| a[i][0] - p[i][0]);
    let level = rms(&|i| p[i][0]);
    assert!(diff < level * 0.1, "{diff} {level}");
    assert_ne!(a, p);
    // バイナリの `Sequencer` と `Player` がサンプル単位で同じ
    let bin = encode(&song).unwrap();
    let mut seq = Sequencer::<4>::new(&bin, SR).unwrap();
    assert_eq!(seq.pcm_bank(), Some(&small[..]));
    let mut synth = PcmSynth::new(seq.pcm_bank().unwrap(), SR, song.tracks.len()).unwrap();
    let mut pl = player(Arc::new(song.clone()), SR);
    let mut i = 0;
    while !pl.is_finished() {
        let mut want = [[0.0f32; 2]; 1];
        pl.render(&mut want);
        seq.step(&mut synth);
        assert_eq!(
            pikopiko::Synth::next(&mut synth, u32::MAX),
            want[0],
            "フレーム {i}"
        );
        i += 1;
    }
    assert_eq!(compile("#synth pcm format=adpcm4\nA c", &d).1, ["E0502"]);
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn a_broken_bank_is_refused() {
    let d = dir("broken");
    write_hit(&d, "kick.wav", 60);
    let song = compile("#synth pcm\n#sample 0 \"kick.wav\"\nA c", &d)
        .0
        .unwrap();
    let mut bin = encode(&song).unwrap();
    // 録音の表の速さ（ブロックの中身の先頭 2 バイト）を範囲の外にする
    let cfg = song.primary_synth();
    let bank = bank_bytes(&cfg.samples, rate(cfg));
    let at = bin
        .windows(bank.len())
        .position(|w| w == &bank[..])
        .unwrap();
    bin[at] = 0;
    bin[at + 1] = 0;
    assert!(Sequencer::<4>::new(&bin, SR).is_err());
    std::fs::remove_dir_all(&d).ok();
}

#[cfg(feature = "fm4")]
#[test]
fn each_pcm_gets_its_own_bank() {
    let d = dir("banks");
    write_hit(&d, "kick.wav", 60);
    write_hit(&d, "hat.wav", 3000);
    // `on=` のない `#sample` は全部の音源に渡る。`on=トラック` はそのトラックの音源だけ
    let src = "#synth pcm A-B\n#synth pcm C-D\n#sample 0 \"kick.wav\" on=A\n#sample 0 \"hat.wav\" on=D\n#sample 1 \"kick.wav\"\nA @0 c @1 c\nC @0 c @1 c";
    let (song, codes) = compile(src, &d);
    let song = song.unwrap_or_else(|| panic!("{codes:?}"));
    let paths = |i: usize| -> Vec<(u8, String)> {
        song.synths[i]
            .samples
            .iter()
            .map(|a| (a.slot, a.path.clone()))
            .collect()
    };
    assert_eq!(paths(0), [(0, "kick.wav".into()), (1, "kick.wav".into())]);
    assert_eq!(paths(1), [(0, "hat.wav".into()), (1, "kick.wav".into())]);
    // バイナリは音源ごとに録音の表を持ち、表どおりに組んだ束は `Player` と同じ音
    let bin = encode(&song).unwrap();
    let seq = Sequencer::<4>::new(&bin, SR).unwrap();
    let b0 = seq.pcm_bank_of(0).unwrap();
    let b1 = seq.pcm_bank_of(1).unwrap();
    assert_ne!(b0, b1);
    assert_eq!(seq.pcm_bank(), Some(b0));
    assert_eq!(seq.header().pcm_bank as usize, b0.len() + b1.len());
    {
        // 割り当て表のとおりに `Rack` を組み、音源ごとにバイナリの録音の表を借りて鳴らす
        use pikopiko::Synth;
        use pikopiko_runtime::rack::Rack;
        let mut seq = Sequencer::<4>::new(&bin, SR).unwrap();
        let mut rack: Rack<Box<dyn Synth>, Vec<[f32; 2]>> = Rack::new();
        for i in 0..seq.header().synths {
            // `Box<dyn Synth>` に入れるので表を写す（マイコンでは `&[u8]` のまま借りる）
            let bank = seq.pcm_bank_of(i).unwrap().to_vec();
            let synth = PcmSynth::new(bank, SR, seq.synth_channels(i)).unwrap();
            rack.push(Box::new(synth) as Box<dyn Synth>).unwrap();
        }
        seq.route_rack(&mut rack).unwrap();
        let want = render(&Arc::new(song.clone()));
        let mut got = vec![[0.0f32; 2]; want.len()];
        for c in got.chunks_mut(333) {
            seq.render(&mut rack, c);
        }
        assert_eq!(got, want);
    }
    // どの音源も受け持たないトラックは E0228
    let (_, codes) = compile("#synth pcm A-B\n#sample 0 \"kick.wav\" on=F\nA c", &d);
    assert_eq!(codes, ["E0228"]);
    // fm4 と組み合わせた曲は、録音の表と音源の割り当て表の両方を持つ
    let src = "#synth fm4 A-B\n#synth pcm C-D\n#sample 0 \"kick.wav\" on=C\nA @2 o2 c\nC @0 c";
    let song = compile(src, &d).0.unwrap();
    assert!(song.synths[0].samples.is_empty());
    let bin = encode(&song).unwrap();
    let seq = Sequencer::<4>::new(&bin, SR).unwrap();
    assert_eq!(seq.header().synths, 2);
    assert!(seq.pcm_bank_of(0).is_none() && seq.pcm_bank_of(1).is_some());
    std::fs::remove_dir_all(&d).ok();
}

/// 効果音は BGM の音源の録音の表で鳴る。`Player` の割り込みとランタイムの `Interrupt` が同じ。
#[test]
fn sound_effects_interrupt_with_the_bgm_bank() {
    use pikopiko::SfxChannels;
    use pikopiko_runtime::interrupt::Interrupt;

    let d = dir("sfx");
    write_hit(&d, "kick.wav", 60);
    write_hit(&d, "hat.wav", 3000);
    let bgm = compile(SONG, &d).0.unwrap();
    let fx = compile("#synth pcm\nA t240 @1 o5 l16 c d e", &d).0.unwrap();
    let mut p = player(Arc::new(bgm.clone()), SR);
    let id = p.register_sfx(&fx).unwrap();
    let mut want = vec![[0.0f32; 2]; 3000];
    p.render(&mut want);
    p.play_sfx(id, SfxChannels::AUTO, 0, false).unwrap();
    let mut rest = vec![[0.0f32; 2]; SR as usize * 2];
    for c in rest.chunks_mut(300) {
        p.render(c);
    }
    want.extend(rest);

    let bgm_bin = encode(&bgm).unwrap();
    let fx_bin = encode(&fx).unwrap();
    let mut seq = Sequencer::<4>::new(&bgm_bin, SR).unwrap();
    let mut synth = PcmSynth::new(seq.pcm_bank().unwrap(), SR, bgm.tracks.len()).unwrap();
    let mut fx_seq = Sequencer::<1>::new(&fx_bin, SR).unwrap();
    let mut ints = Interrupt::<4, 8>::new();
    for (i, prm) in pikopiko::synth::pcm::PCM.params.iter().enumerate() {
        ints.set_param_info(
            i as u8,
            prm.default,
            prm.scope == pikopiko::synth::Scope::Synth,
        );
    }
    ints.set_default_tone(bgm.default_tone);
    let mut got = vec![[0.0f32; 2]; 3000];
    ints.render(&mut synth, &mut seq, &mut [&mut fx_seq], &mut got);
    ints.start(&mut synth, 0, 1, SfxChannels::AUTO, 0, fx.default_tone)
        .unwrap();
    let mut rest = vec![[0.0f32; 2]; SR as usize * 2];
    for c in rest.chunks_mut(256) {
        ints.render(&mut synth, &mut seq, &mut [&mut fx_seq], c);
    }
    got.extend(rest);
    let first = got.iter().zip(&want).position(|(a, b)| a != b);
    assert_eq!(first, None, "ずれ始め");
    std::fs::remove_dir_all(&d).ok();
}

/// 組み込みのドラムキットの曲（WAV も読み込みの口も要らない）。
const KIT_SONG: &str = "#synth pcm\n#sample 0 \"@pcm/kick\"\n#sample 1 \"@pcm/snare\"\n#sample 2 \"@pcm/hat\"\n#sample 3 \"@pcm/open_hat\"\n#sample 4 \"@pcm/clap\"\n#sample 5 \"@pcm/tom\"\n#sample 6 \"@pcm/crash\"\n#sample 7 \"@pcm/rim\"\nA t140 l8 [@0 c c @1 c @0 c r c @1 c @4 c]2 @6 c2\nB t140 @2 l16 [c c @3 c8 @2]8\nC t140 @5 l8 r1 o5 c o4 a f c @7 c4 c4";

#[test]
fn the_built_in_kit_needs_no_files() {
    let (song, d) = pikopiko::synth::compile(KIT_SONG);
    assert!(d.is_empty(), "{d:?}");
    let song = Arc::new(song.unwrap());
    let cfg = song.primary_synth();
    let b = Bank::parse(&bank_bytes(&cfg.samples, rate(cfg))).unwrap();
    assert!(b.slots.iter().all(Option::is_some));
    let pcm = render(&song);
    assert!(peak(&pcm) > 0.3);
    assert_eq!(hash(&pcm), KIT_EXPECTED, "len {}", pcm.len());
    // バイナリにでき、`Sequencer` で同じ音
    let bin = encode(&song).unwrap();
    let mut seq = Sequencer::<4>::new(&bin, SR).unwrap();
    let mut synth = PcmSynth::new(seq.pcm_bank().unwrap(), SR, song.tracks.len()).unwrap();
    let mut p = player(song.clone(), SR);
    while !p.is_finished() {
        let mut want = [[0.0f32; 2]; 1];
        p.render(&mut want);
        seq.step(&mut synth);
        assert_eq!(pikopiko::Synth::next(&mut synth, u32::MAX), want[0]);
    }
    // 知らない名前は E0601
    let (_, d) = pikopiko::synth::compile("#synth pcm\n#sample 0 \"@pcm/cowbell\"\nA c");
    assert_eq!(d.iter().map(|d| d.code).collect::<Vec<_>>(), ["E0601"]);
}

/// [`KIT_SONG`] の音のハッシュ。キットの合成を意図して変えたら更新する。
const KIT_EXPECTED: u64 = 1184017787839402365;

/// 取扱説明書の「PCM」の例は、組み込みのドラムキットだけで誤りも警告もなく通る。
#[cfg(feature = "fm4")]
#[test]
fn user_guide_example_uses_the_kit() {
    for guide in [
        include_str!("../../../docs/guide/05-synths.md"),
        include_str!("../../../docs/en/guide/05-synths.md"),
    ] {
        let ch = &guide[guide.find("## PCM").unwrap()..guide.find("## SN76489").unwrap()];
        let start = ch.find("```text\n").unwrap() + 8;
        let src = &ch[start..start + ch[start..].find("```").unwrap()];
        let (song, d) = pikopiko::synth::compile(src);
        assert!(song.is_some() && d.is_empty(), "{d:?}");
        for n in pikopiko::synth::pcm::kit::NAMES {
            assert!(ch.contains(&format!("`{n}`")), "{n}");
        }
    }
}

/// 組み込みのドラムキットを試聴フレーズ（`o1 a` を元の高さにする）で測ると、どれも種類の目安
/// （時間の形）に入り、目安の音量からの離れ方は、スネア・ハイハット・タム・クラッシュがキック以上で
/// キックより 6dB を超えて大きくならない（同じ `v` で鳴らしたとき、キックに埋もれず、前に出すぎない）。
#[test]
fn the_kit_fits_the_drum_targets_and_is_balanced() {
    use pikopiko::report::tone::{self, Category, Metric};
    let kit = [
        ("kick", Category::Kick),
        ("snare", Category::Snare),
        ("hat", Category::Hat),
        ("open_hat", Category::Hat),
        ("clap", Category::Snare),
        ("tom", Category::Tom),
        ("crash", Category::Crash),
    ];
    let mut offsets = Vec::new();
    for (name, cat) in kit {
        // 試聴フレーズは o1 a（33）で鳴らすので、元の高さを 33 にして録音どおりの速さにする
        let timbre = format!("#sample 0 \"@pcm/{name}\" 33\n@0");
        let mml = tone::audition_mml(cat, "pcm", &timbre);
        let (song, d) = pikopiko::synth::compile(&mml);
        let song = song.unwrap_or_else(|| panic!("{name}: {d:?}"));
        let r = tone::report(cat, &song, mml, 44_100);
        assert!(r.deviations.is_empty(), "{name}: {:?}", r.deviations);
        let loud = cat
            .rules()
            .into_iter()
            .find(|r| r.metric == Metric::Lufs)
            .unwrap();
        let center = (loud.min.unwrap() + loud.max.unwrap()) / 2.0;
        offsets.push((name, r.metrics.lufs - center));
    }
    let kick = offsets[0].1;
    for &(name, off) in &offsets[1..] {
        if name == "clap" {
            // クラップは手拍子の薄い音なので、釣り合いは見ない（目安の形に入ることだけ確かめる）
            continue;
        }
        assert!(
            off >= kick - 0.5 && off <= kick + 6.0,
            "{name}: {off} (kick {kick}) {offsets:?}"
        );
    }
}

/// WAV に `smpl` チャンク（ループ 1 つ。終わりは含む位置）を足す。
fn with_smpl(mut wav: Vec<u8>, start: u32, end_inclusive: u32) -> Vec<u8> {
    let mut chunk = vec![0u8; 36 + 24];
    chunk[28..32].copy_from_slice(&1u32.to_le_bytes());
    chunk[36 + 8..36 + 12].copy_from_slice(&start.to_le_bytes());
    chunk[36 + 12..36 + 16].copy_from_slice(&end_inclusive.to_le_bytes());
    wav.extend_from_slice(b"smpl");
    wav.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
    wav.extend_from_slice(&chunk);
    let riff = (wav.len() - 8) as u32;
    wav[4..8].copy_from_slice(&riff.to_le_bytes());
    wav
}

#[test]
fn loop_points_from_the_directive_and_the_wav() {
    let d = dir("loop");
    write_hit(&d, "hit.wav", 300);
    // 44.1kHz の WAV の 4410〜8820 フレーム（0.1〜0.2 秒）を 16kHz に直すと 1600〜3200
    let wav = std::fs::read(d.join("hit.wav")).unwrap();
    std::fs::write(d.join("smpl.wav"), with_smpl(wav, 4410, 8819)).unwrap();
    let info = |src: &str| {
        let (song, codes) = compile(src, &d);
        assert!(codes.is_empty(), "{codes:?}");
        let song = song.unwrap();
        let cfg = song.primary_synth();
        let b = Bank::parse(&bank_bytes(&cfg.samples, rate(cfg))).unwrap();
        let s = b.slots[0].unwrap();
        (s.loop_start, s.loop_len)
    };
    assert_eq!(
        info("#synth pcm\n#sample 0 \"hit.wav\" 60 loop=4410,8820\nA c"),
        (1600, 1600)
    );
    assert_eq!(
        info("#synth pcm\n#sample 0 \"hit.wav\" loop=4410\nA c"),
        (1600, 1600)
    );
    assert_eq!(
        info("#synth pcm\n#sample 0 \"smpl.wav\"\nA c"),
        (1600, 1600)
    );
    assert_eq!(
        info("#synth pcm\n#sample 0 \"smpl.wav\" loop=off\nA c"),
        (0, 0)
    );
    assert_eq!(info("#synth pcm\n#sample 0 \"hit.wav\"\nA c"), (0, 0));
    // 終わりが始まりより前・知らない値は E0228
    for bad in ["loop=9,3", "loop=x", "61 62"] {
        let src = format!("#synth pcm\n#sample 0 \"hit.wav\" {bad}\nA c");
        assert_eq!(compile(&src, &d).1, ["E0228"], "{bad}");
    }
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn a_looped_recording_sustains_while_held() {
    let d = dir("sustain");
    write_hit(&d, "hit.wav", 300);
    // 0.2 秒の録音を 0.1〜0.2 秒でループし、1 秒（t60 の 4 分音符）押して 50ms で下げる
    let src = "#synth pcm\n#sample 0 \"hit.wav\" loop=4410\nA t60 %release=50 c4 r4";
    let song = compile(src, &d).0.unwrap();
    let pcm = render(&Arc::new(song.clone()));
    let at = |s: f32| {
        pcm[(s * SR as f32) as usize..((s + 0.05) * SR as f32) as usize]
            .iter()
            .map(|f| f[0].abs())
            .fold(0.0, f32::max)
    };
    assert!(at(0.8) > 0.05, "押している間はループで鳴り続ける");
    assert!(at(1.2) == 0.0, "離して 50ms 後には止まる");
    // バイナリでも同じ音
    let bin = encode(&song).unwrap();
    let mut seq = Sequencer::<4>::new(&bin, SR).unwrap();
    let mut synth = PcmSynth::new(seq.pcm_bank().unwrap(), SR, song.tracks.len()).unwrap();
    for (i, want) in pcm.iter().enumerate().take(SR as usize * 3 / 2) {
        seq.step(&mut synth);
        assert_eq!(
            pikopiko::Synth::next(&mut synth, u32::MAX),
            *want,
            "フレーム {i}"
        );
    }
    std::fs::remove_dir_all(&d).ok();
}

/// デモ曲 `songs/fm4/demo_16bit_stage.mml`（fm4・sn76489・pcm の組み合わせ）は、誤りも警告もなく通り、
/// イベント列バイナリにでき、`v` で決めた釣り合いで鳴らしても ±1 に届かない（音割れしない）。
#[cfg(all(feature = "fm4", feature = "sn76489"))]
#[test]
fn the_16bit_stage_demo() {
    let src = include_str!("../songs/fm4/demo_16bit_stage.mml");
    let (song, d) = pikopiko::synth::compile(src);
    assert!(d.is_empty(), "{d:?}");
    let song = song.unwrap();
    assert_eq!(song.synths.len(), 3);
    let bin = encode(&song).expect("イベント列バイナリにできる");
    let seq = Sequencer::<16>::new(&bin, SR).unwrap();
    assert!(seq.pcm_bank().is_some());
    let pcm = render(&Arc::new(song));
    assert!(pcm.len() > SR as usize * 50, "約 55 秒");
    let p = peak(&pcm);
    assert!((0.5..0.98).contains(&p), "{p}");
}

/// 音色集 `@pcm/all` は組み込みの録音を決まったスロットに読み、全部の音色が誤りも警告もなく鳴る。
#[test]
fn the_tone_library_loads_the_kit_into_fixed_slots() {
    let src = "#synth pcm\n#include \"@pcm/all\"\nA o1 l8 $pcm_kick a $pcm_tight_kick a $pcm_low_kick a $pcm_snare a $pcm_high_snare a $pcm_clap a $pcm_rim a\nB o1 l8 $pcm_hat a $pcm_open_hat a $pcm_pedal_hat a $pcm_crash a $pcm_splash a $pcm_dark_crash a\nC o1 l8 $pcm_tom a $pcm_high_tom a $pcm_low_tom a $pcm_timpani a $pcm_gong a $pcm_metal a";
    let (song, d) = pikopiko::synth::compile(src);
    assert!(d.is_empty(), "{d:?}");
    let song = Arc::new(song.unwrap());
    let mut slots: Vec<(u8, &str, Option<u8>)> = song
        .primary_synth()
        .samples
        .iter()
        .map(|s| (s.slot, s.path.as_str(), s.root_key))
        .collect();
    slots.sort();
    let names = pikopiko::synth::pcm::kit::NAMES;
    let want: Vec<(u8, String, Option<u8>)> = (0..8u8)
        .map(|i| (i, format!("@pcm/{}", names[i as usize]), Some(33)))
        .collect();
    let got: Vec<(u8, String, Option<u8>)> = slots
        .iter()
        .map(|&(s, p, r)| (s, p.to_string(), r))
        .collect();
    assert_eq!(got, want);
    assert!(peak(&render(&song)) > 0.3);
}

/// 曲の本文の `#sample` は、音色集が読んだ同じスロットの録音より優先する（書いた順によらない）。
#[test]
fn the_song_body_overrides_a_library_slot() {
    let d = dir("override");
    write_hit(&d, "hit.wav", 220);
    for src in [
        "#synth pcm\n#include \"@pcm/kick\"\n#sample 0 \"hit.wav\"\nA o1 $pcm_kick a",
        "#synth pcm\n#sample 0 \"hit.wav\"\n#include \"@pcm/kick\"\nA o1 $pcm_kick a",
    ] {
        let (song, codes) = compile(src, &d);
        assert!(codes.is_empty(), "{codes:?}");
        let song = song.unwrap();
        let s = &song.primary_synth().samples;
        assert_eq!(s.len(), 1, "{src}");
        assert_eq!(s[0].path, "hit.wav");
    }
    std::fs::remove_dir_all(&d).ok();
}

/// 読み込まれる側に書けるのは組み込みの録音だけ。ファイルの録音は E0603。
#[test]
fn an_included_file_cannot_load_a_file_recording() {
    let d = dir("included");
    write_hit(&d, "hit.wav", 220);
    std::fs::write(d.join("lib.mml"), "#sample 0 \"hit.wav\"\n$x = @0\n").unwrap();
    let (_, codes) = compile("#synth pcm\n#include \"lib.mml\"\nA $x c", &d);
    // 録音は読まれないので、空のスロットの警告も出る
    assert_eq!(codes, ["E0603", "W0115"]);
    std::fs::write(d.join("ok.mml"), "#sample 0 \"@pcm/kick\"\n$x = @0\n").unwrap();
    let (song, codes) = compile("#synth pcm\n#include \"ok.mml\"\nA $x c", &d);
    assert!(song.is_some() && codes.is_empty(), "{codes:?}");
    std::fs::remove_dir_all(&d).ok();
}

/// 取扱説明書の「PCM」の音色集の例は、誤りも警告もなく通る。
#[cfg(feature = "fm4")]
#[test]
fn user_guide_library_example_compiles() {
    for guide in [
        include_str!("../../../docs/guide/05-synths.md"),
        include_str!("../../../docs/en/guide/05-synths.md"),
    ] {
        let ch = &guide[guide.find("## PCM").unwrap()..guide.find("## SN76489").unwrap()];
        let at = ch.find("#include \"@pcm/drums\"").unwrap();
        let start = ch[..at].rfind("```text\n").unwrap() + 8;
        let src = &ch[start..start + ch[start..].find("```").unwrap()];
        let (song, d) = pikopiko::synth::compile(src);
        assert!(song.is_some() && d.is_empty(), "{d:?}");
    }
}
