//! `#synth sfx` の曲をイベント列バイナリにして、マイコンの音源（`pikopiko_runtime::synth::sfx::SfxSynth`）と
//! `Sequencer` で鳴らした音が、PC の `Player` とサンプル単位で同じになること（PC のリミッターが効かない大きさで）。
//! 曲の終わりの余韻（鳴り終わらない効果音）も最後まで同じ長さで鳴り、マイコンでは使われない PC のトラックの
//! ミキサーの値は W0122 で知らせる。
#![cfg(feature = "sfx")]

use std::sync::Arc;

use pikopiko::export::binary::{encode, ignored_mixer};
use pikopiko::synth;
use pikopiko::{Command, SfxChannels, Song, Synth};
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::interrupt::Interrupt;
use pikopiko_runtime::notice::SeqNotice;
use pikopiko_runtime::rack::Rack;
use pikopiko_runtime::synth::sfx::SfxSynth;

const SR: u32 = 22_050;

fn compile(src: &str) -> Song {
    let (song, diags) = synth::compile(src);
    assert!(diags.is_empty(), "{src}: {diags:?}");
    song.unwrap()
}

/// `Player` が鳴り終わるまで 1 フレームずつ、バイナリを `Sequencer` と `SfxSynth` で鳴らした音と比べる。
/// 比べたフレームの数を返す。`Sequencer` も同じフレーム（余韻が無いときは 1 つ後の無音のフレーム）で
/// 鳴り終わり、終わりの通知を出す。
fn assert_same_to_the_end(src: &str) -> usize {
    let song = compile(src);
    let bin = encode(&song).unwrap();
    let mut p = synth::player(Arc::new(song.clone()), SR);
    let mut seq = Sequencer::<8>::new(&bin, SR).unwrap();
    let mut s = SfxSynth::<8>::new(SR, song.tracks.len());
    let (mut want, mut got) = ([[0.0f32; 2]; 1], [[0.0f32; 2]; 1]);
    let mut i = 0;
    let mut heard = false;
    while !p.is_finished() {
        assert!(i < SR as usize * 30, "{src}: 終わらない");
        assert!(!seq.is_finished(), "{src}: {i} フレーム目で先に終わった");
        p.render(&mut want);
        seq.render(&mut s, &mut got);
        assert_eq!(got, want, "{src} の {i} フレーム目");
        heard |= want[0] != [0.0, 0.0];
        i += 1;
    }
    assert!(heard, "{src}: 音が出ていない");
    if !seq.is_finished() {
        // 曲の終わりに鳴っている音が無いときだけ、`Player` は PC のリミッターの遅れの分を鳴らし終えた
        // 1 つ前のフレームで終わる。`Sequencer` は曲の終わりのフレーム（無音）で終わる
        seq.render(&mut s, &mut got);
        assert_eq!(got, [[0.0, 0.0]], "{src}: 終わりのフレームは無音");
        assert_eq!(
            s.tail_frames(),
            0,
            "{src}: 1 フレーム遅れるのは余韻が無いときだけ"
        );
    }
    assert!(
        seq.is_finished(),
        "{src}: Player と同じか 1 つ後のフレームで終わる"
    );
    let notices: Vec<_> = std::iter::from_fn(|| seq.poll_notice()).collect();
    assert_eq!(notices.last(), Some(&SeqNotice::Finished), "{src}");
    i
}

/// 内蔵の音色 `@0`〜`@7` を 1 つずつ。曲の長さより長く鳴る効果音（爆発など）は、余韻として最後まで鳴る。
#[test]
fn every_tone_matches_the_player() {
    for tone in 0..8 {
        let src = format!("#synth sfx\nA t150 @{tone} o4 l8 c r e r16");
        let frames = assert_same_to_the_end(&src);
        // 曲は 8 分音符 3 つ半（0.7 秒）。効果音の残りを鳴らすので、たいていはそれより長い
        assert!(frames >= SR as usize * 7 / 10, "{src}: {frames}");
    }
}

/// 複数のトラック・パン（左右へ寄せきる・途中の位置）・音量・`%` の上書き・`v` の変更。
#[test]
fn tracks_pan_and_params_match_the_player() {
    assert_same_to_the_end(
        "#synth sfx\nA t140 @0 %pan=0 v12 o4 l8 c r c4\nB @1 %pan=16 v9 o5 r8 c4 %freq=90 c8\n\
         C @5 %pan=5 v10 o3 l4 c %pan=11 e\nD @7 %pan=8 %vol=30 %sustain=40 o4 l2 g",
    );
}

/// 同じトラックで鳴らし直すと前の音を 2ms で絞る。音量エンベロープ・ビブラート・ポルタメントも同じ音。
#[test]
fn retrigger_and_effects_match_the_player() {
    assert_same_to_the_end("#synth sfx\nA t180 v13 @2 %sustain=60 o4 l16 c c c e8 c");
    assert_same_to_the_end(
        "#synth sfx\n@env fall = 15 12 9 6 3\n@vib wide = 6 50 40\n\
         A t120 @7 %sustain=60 @env fall o4 l4 c @vib wide e {c g}4",
    );
}

/// ループ：戻った後も同じ音。PC はループで戻る直前の、リミッターの先読みの分（`Synth::latency_frames`、
/// 数ミリ秒）を鳴らさずに捨てる（リミッターを空にするため）ので、その間だけは PC が無音になる。
#[test]
fn loop_matches_the_player_except_the_lookahead() {
    let src =
        "#synth sfx\nA t160 @1 o4 l8 c r * @7 %sustain=20 e r16 g16 g4\nB @3 %vol=30 o5 l4 r c c";
    let song = compile(src);
    let bin = encode(&song).unwrap();
    let mut p = synth::player(Arc::new(song.clone()), SR);
    let lat = synth::create(synth::all(), song.primary_synth(), SR, song.tracks.len())
        .latency_frames() as usize;
    assert!(lat > 0);
    let mut seq = Sequencer::<8>::new(&bin, SR).unwrap();
    let mut s = SfxSynth::<8>::new(SR, song.tracks.len());
    p.handle(Command::SetLooping(true));
    seq.set_looping(true);
    let total = SR as usize * 4;
    // 戻ったフレーム（ループの通知が出たフレーム）
    let mut jumps = Vec::new();
    let (mut want, mut got) = (Vec::new(), Vec::new());
    let mut f = [[0.0f32; 2]; 1];
    for i in 0..total {
        p.render(&mut f);
        want.push(f[0]);
        seq.render(&mut s, &mut f);
        got.push(f[0]);
        while let Some(n) = seq.poll_notice() {
            if matches!(n, SeqNotice::Looped(_)) {
                jumps.push(i);
            }
        }
    }
    assert!(seq.loops_done() >= 2, "{}", seq.loops_done());
    assert_eq!(seq.loops_done(), p.loops_done());
    // 違うのは、戻る直前の lat フレームの中で、PC が無音のところだけ
    let differs: Vec<usize> = (0..total).filter(|&i| got[i] != want[i]).collect();
    assert!(!differs.is_empty(), "戻る直前にも音が鳴っている曲にした");
    for &i in &differs {
        assert_eq!(want[i], [0.0, 0.0], "{i} フレーム目");
        assert!(
            jumps.iter().any(|&j| j > i && j - i <= lat),
            "{i} フレーム目は戻る直前ではない（{jumps:?}）"
        );
    }
}

/// シーク：移った後も同じ音。PC はシークした後、リミッターの先読みの分だけ遅れて鳴るので、比べるときは
/// PC の最後のリミッターを外す（外しても、効かない大きさの音は同じ値）。
#[test]
fn seek_matches_the_player_without_the_lookahead() {
    let src =
        "#synth sfx\nA t160 @1 o4 l8 c r @7 %sustain=20 e r16 g16 r4\nB @3 %pan=3 o5 l4 r c r c";
    let song = compile(src);
    let bin = encode(&song).unwrap();
    let mut p = synth::player(Arc::new(song.clone()), SR);
    p.set_master_limiter(false);
    let mut seq = Sequencer::<8>::new(&bin, SR).unwrap();
    let mut s = SfxSynth::<8>::new(SR, song.tracks.len());
    let (mut want, mut got) = ([[0.0f32; 2]; 1], [[0.0f32; 2]; 1]);
    let mut heard = 0;
    for i in 0..SR as usize * 2 {
        if i == 5000 || i == 20000 {
            let t = song.length_ticks * (1 + i as u64 / 10000) / 4;
            p.handle(Command::Seek(t));
            seq.seek(t);
        }
        p.render(&mut want);
        seq.render(&mut s, &mut got);
        assert_eq!(got, want, "{i} フレーム目");
        heard += usize::from(want[0] != [0.0, 0.0]);
    }
    assert!(heard > SR as usize / 2, "{heard}");
}

/// 曲の終わりの余韻：`Sequencer` は音源の `tail_frames` の分だけ鳴らしてから終わる（`fm4` も同じ）。
#[test]
fn sequencer_plays_the_tail() {
    // 0.1 秒の曲で、約 2 秒鳴る爆発を鳴らす
    let song = compile("#synth sfx\nA t150 @2 %sustain=100 %decay=100 o3 c32");
    let bin = encode(&song).unwrap();
    let mut seq = Sequencer::<1>::new(&bin, SR).unwrap();
    let mut s = SfxSynth::<1>::new(SR, 1);
    let mut out = vec![[0.0f32; 2]; SR as usize * 3];
    seq.render(&mut s, &mut out);
    let last = out.iter().rposition(|f| f[0] != 0.0).unwrap();
    assert!(last > SR as usize * 19 / 10, "{last}");
    assert!(seq.is_finished());
    // シークすると余韻をやめて、そこから鳴らし直す
    seq.seek(0);
    assert!(!seq.is_finished());
    let mut one = [[0.0f32; 2]; 64];
    seq.render(&mut s, &mut one);
    assert!(!seq.is_finished());
}

/// 余韻を鳴らしている間は終わっていない。止めると余韻も鳴らさない。終わりの通知は余韻の後に 1 回だけ。
#[test]
fn finished_comes_after_the_tail() {
    let song = compile("#synth sfx\nA t240 @2 o3 c64");
    let bin = encode(&song).unwrap();
    let mut seq = Sequencer::<1>::new(&bin, SR).unwrap();
    let mut s = SfxSynth::<1>::new(SR, 1);
    let mut out = vec![[0.0f32; 2]; SR as usize / 10];
    seq.render(&mut s, &mut out);
    assert!(
        !seq.is_finished(),
        "曲（約 0.03 秒）は終わったが、余韻を鳴らしている"
    );
    assert_eq!(seq.poll_notice(), None);
    seq.stop();
    assert!(seq.is_finished());
    seq.render(&mut s, &mut out);
    assert!(out.iter().all(|f| *f == [0.0, 0.0]));

    let mut seq = Sequencer::<1>::new(&bin, SR).unwrap();
    let mut s = SfxSynth::<1>::new(SR, 1);
    let mut n = 0;
    while !seq.is_finished() {
        seq.render(&mut s, &mut out);
        n += out.len();
    }
    assert!(n > SR as usize * 7 / 10, "{n}");
    let notices: Vec<_> = std::iter::from_fn(|| seq.poll_notice()).collect();
    assert_eq!(notices, [SeqNotice::Finished]);
}

/// BGM（`ay`）と効果音の音源（`sfx`）を組み合わせた曲：`Rack` で束ね、`sfx` の効果音を割り込ませても
/// `Player` と同じ音。
#[test]
fn interrupt_in_a_rack_with_bgm_matches_the_player() {
    let bgm_src =
        "#synth ay A-C\n#synth sfx D-E\nA t140 l8 c e g >c< d f a b\nB o3 l4 c g c g\nC r1\n\
                   D @0 o4 l4 r c r c\nE @5 %pan=12 o4 l2 r c";
    let fx_src = "#synth sfx\nA t180 @1 %pan=4 o5 l16 c c";
    let bgm = compile(bgm_src);
    let fx = compile(fx_src);
    let frames = SR as usize * 2;

    let mut p = synth::player(Arc::new(bgm.clone()), SR);
    // PC の効果音は、リミッターの先読みの分だけ遅れて鳴り始めるので、比べるときは外す
    p.set_master_limiter(false);
    let id = p.register_sfx(&fx).unwrap();
    let mut want = vec![[0.0f32; 2]; 3000 + frames];
    p.render(&mut want[..3000]);
    p.play_sfx(id, SfxChannels::AUTO, 0, false).unwrap();
    for c in want[3000..].chunks_mut(300) {
        p.render(c);
    }

    let bgm_bin = encode(&bgm).unwrap();
    let fx_bin = encode(&fx).unwrap();
    let mut seq = Sequencer::<5>::new(&bgm_bin, SR).unwrap();
    assert_eq!(seq.synth_name(0), Some("ay-3-8912"));
    assert_eq!(seq.synth_name(1), Some("sfx"));
    let ay_config = bgm.synths.iter().find(|c| c.name == "ay-3-8912").unwrap();
    let mut rack: Rack<Box<dyn Synth>, Vec<[f32; 2]>> = Rack::new();
    rack.push(synth::create(
        synth::all(),
        ay_config,
        SR,
        seq.synth_channels(0),
    ))
    .unwrap();
    rack.push(Box::new(SfxSynth::<2>::new(SR, seq.synth_channels(1))))
        .unwrap();
    seq.route_rack(&mut rack).unwrap();
    let mut fx_seq = Sequencer::<1>::new(&fx_bin, SR).unwrap();
    let mut ints = Interrupt::<5, 64>::new();
    for (i, prm) in synth::sfx::SFX.params.iter().enumerate() {
        ints.set_param_info(i as u8, prm.default, prm.scope == synth::Scope::Synth);
    }
    let tracks = bgm.synth_tracks(1);
    let mask = tracks.iter().fold(0u32, |m, &t| m | 1 << t);
    ints.set_scope(mask, tracks[0] as u8);
    ints.set_default_tone(bgm.default_tone);
    let mut got = vec![[0.0f32; 2]; 3000 + frames];
    ints.render(&mut rack, &mut seq, &mut [&mut fx_seq], &mut got[..3000]);
    ints.start(&mut rack, 0, 1, SfxChannels::AUTO, 0, fx.default_tone)
        .unwrap();
    for c in got[3000..].chunks_mut(256) {
        ints.render(&mut rack, &mut seq, &mut [&mut fx_seq], c);
    }
    let first = got.iter().zip(&want).position(|(a, b)| a != b);
    assert_eq!(first, None, "ずれ始め");
    // 効果音が鳴った（効果音なしの BGM と違う）
    let mut alone = synth::player(Arc::new(bgm), SR);
    alone.set_master_limiter(false);
    let mut base = vec![[0.0f32; 2]; 3000 + frames];
    for c in base.chunks_mut(300) {
        alone.render(c);
    }
    assert_ne!(&want[3000..6000], &base[3000..6000]);
}

/// マイコンでは使われない PC のトラックのミキサーの値（合成エンジンの一覧の後ろ）を書いた曲は W0122。
/// マイコンでも効くパン・音量と、ほかの合成エンジンの値は知らせない。
#[test]
fn mixer_values_are_reported_as_unused_in_the_binary() {
    let warn = |src: &str| ignored_mixer(&compile(src), synth::all()).map(|d| d.code);
    for src in [
        "#synth sfx\nA %comp=50 c",
        "#synth sfx\nA @1 c %rev=30 c",
        "#synth sfx\nA c\nB %fader=80 c",
        "#synth sfx\nA %master=150 c",
    ] {
        assert_eq!(warn(src), Some("W0122"), "{src}");
    }
    for src in [
        "#synth sfx\nA c",
        "#synth sfx\nA %pan=2 %vol=40 c",
        "#synth sfx\nA @2 %freq=70 %flange=20 %alias=1 c",
    ] {
        assert_eq!(warn(src), None, "{src}");
    }
    // 知らせても書き出しは止めない（マイコンの音源は読み飛ばす）
    let song = compile("#synth sfx\nA %comp=50 @1 c");
    let bin = encode(&song).unwrap();
    let mut seq = Sequencer::<1>::new(&bin, SR).unwrap();
    let mut s = SfxSynth::<1>::new(SR, 1);
    let mut out = vec![[0.0f32; 2]; 2000];
    seq.render(&mut s, &mut out);
    assert!(out.iter().any(|f| f[0] != 0.0));
}
