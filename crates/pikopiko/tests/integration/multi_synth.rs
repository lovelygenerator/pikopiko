//! 1 曲で音源を組み合わせる（範囲つきの `#synth`）：割り当て、音が音源ごとの曲の和になること、診断、
//! イベント列バイナリの音源の割り当て表。

use pikopiko::export::binary::encode;
use pikopiko::Song;
use pikopiko_runtime::binary::{DecodeError, Sequencer};

const SR: u32 = 44_100;

fn compile(src: &str) -> Song {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(
        diags.iter().all(|d| !d.is_error()),
        "{:?}",
        diags.iter().map(|d| d.message()).collect::<Vec<_>>()
    );
    song.unwrap()
}

fn codes(src: &str) -> Vec<String> {
    let (_, diags) = pikopiko::synth::compile(src);
    diags.iter().map(|d| d.code.to_string()).collect()
}

fn render(song: &Song) -> Vec<[f32; 2]> {
    pikopiko::synth::render(song, SR, 0)
}

// 和が ±1 に収まる音量にする（出力は ±1 で止まるので、超えると和にならない）
const MULTI: &str = "#synth ay A-C\n#synth basic D-E\n\
A t150 v6 o5 l8 c e g e c e g e\nB v6 @1 o4 l4 c c c c\nC v6 @2 l8 c r c r c r c r\n\
D t150 v6 o3 l2 c g\nE v6 @3 l8 c r c r e r e r";
const AY_ONLY: &str = "#synth ay\n\
A t150 v6 o5 l8 c e g e c e g e\nB v6 @1 o4 l4 c c c c\nC v6 @2 l8 c r c r c r c r";
const BASIC_ONLY: &str = "#synth basic\nA t150 v6 o3 l2 c g\nB v6 @3 l8 c r c r e r e r";

#[test]
fn tracks_are_assigned_by_range() {
    let song = compile(MULTI);
    assert!(song.is_multi_synth());
    let names: Vec<&str> = song.synths.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["ay-3-8912", "basic"]);
    assert_eq!(song.track_synths, vec![0, 0, 0, 1, 1]);
    assert_eq!(song.synth_tracks(1), vec![3, 4]);
    assert_eq!(song.primary_synth().name, "ay-3-8912");
    // 音源ごとの音色の知らせは、その音源のチャンネルの順
    assert_eq!(song.synths[1].track_tones.len(), 2);
    // E は既定の音色（basic は @2）と @3
    assert_eq!(song.synths[1].track_tones[1], vec![2, 3]);
}

#[test]
fn single_synth_songs_keep_one_synth() {
    let song = compile("#synth ay\nA c\nC c");
    assert!(!song.is_multi_synth());
    assert_eq!(song.track_synths, vec![0, 0, 0]);
    assert_eq!(song.synth_tracks(0), vec![0, 1, 2]);
}

/// 組み合わせた曲の音は、音源ごとに分けた曲の音の和と同じ（チャンネルは範囲の先頭から振る）。
#[test]
fn sound_is_the_sum_of_each_synth() {
    let multi = render(&compile(MULTI));
    let ay = render(&compile(AY_ONLY));
    let basic = render(&compile(BASIC_ONLY));
    let n = multi.len().max(ay.len()).max(basic.len());
    let at = |v: &[[f32; 2]], i: usize| v.get(i).copied().unwrap_or([0.0; 2]);
    let mut worst = 0.0f32;
    for i in 0..n {
        for c in 0..2 {
            let sum = at(&ay, i)[c] + at(&basic, i)[c];
            worst = worst.max((at(&multi, i)[c] - sum).abs());
        }
    }
    assert!(worst < 1e-6, "差 {worst}");
    assert!(multi.iter().any(|f| f[0].abs() > 0.01));
}

#[test]
fn whole_synth_tracks_outside_ranges_are_silent() {
    // A は範囲の外で、書いていないので空のトラック
    let song = compile("#synth ay B-D\nB t150 o5 c4 e4");
    assert_eq!(song.tracks.len(), 2);
    assert_eq!(song.track_synths, vec![pikopiko::NO_SYNTH, 0]);
    // 範囲を書いた音源が 1 つなら組み合わせではないが、範囲の先頭がチャンネル 0 なので対応表で振り分ける
    assert!(!song.is_multi_synth());
    assert!(song.has_synth_ranges());
    assert_eq!(song.synth_tracks(0), vec![1]);
    let ranged = render(&song);
    let plain = render(&compile("#synth ay\nA t150 o5 c4 e4"));
    assert_eq!(ranged.len(), plain.len());
    assert!(ranged.iter().zip(&plain).all(|(a, b)| a == b));
}

#[test]
fn params_and_tones_are_checked_against_the_tracks_synth() {
    // `%noise` は ay のパラメータ。ay のトラックでは使え、basic のトラックでは使えない
    assert!(codes("#synth ay A-C\n#synth basic D\nA %noise=3 c\nD c").is_empty());
    assert_eq!(
        codes("#synth ay A-C\n#synth basic D\nA c\nD %noise=3 c"),
        ["E0504"]
    );
    // `@3` は basic の音色、ay にはない
    assert_eq!(
        codes("#synth ay A-C\n#synth basic D\nA @3 c\nD @3 c"),
        ["E0505"]
    );
}

#[test]
fn bad_combinations_are_reported() {
    // 範囲のない #synth と混ぜる
    assert_eq!(codes("#synth ay\n#synth basic D\nA c"), ["E0507"]);
    // 範囲のない #synth を 2 つ（今までと同じ誤り）
    assert_eq!(codes("#synth ay\n#synth basic\nA c"), ["E0218"]);
    // 重なる・逆向き・2 つ書く
    assert_eq!(codes("#synth ay A-C\n#synth basic C-E\nA c"), ["E0507"]);
    assert_eq!(codes("#synth ay C-A\nA c"), ["E0507"]);
    assert_eq!(codes("#synth ay A-C D\nA c"), ["E0507"]);
    // 5 つ目
    assert_eq!(
        codes("#synth ay A\n#synth ay B\n#synth ay C\n#synth ay D\n#synth ay E\nA c"),
        ["E0507"]
    );
    // どの範囲にも入らないトラックを書いた
    assert_eq!(codes("#synth ay A-C\n#synth basic D\nA c\nF c"), ["E0507"]);
    // 範囲が音源のチャンネルより多い（ay は 3 つ）
    assert_eq!(codes("#synth ay A-D\n#synth basic E\nA c"), ["E0503"]);
}

/// 割り当て表のとおりに `Rack` を組み、`Sequencer` で鳴らす（使う側の手順と同じ）。
fn via_binary(song: &Song, frames: usize) -> Vec<[f32; 2]> {
    use pikopiko_runtime::rack::Rack;
    let bytes = encode(song).unwrap();
    let mut seq = Sequencer::<26>::new(&bytes, SR).unwrap();
    let mut rack: Rack<Box<dyn pikopiko::Synth>, Vec<[f32; 2]>> = Rack::new();
    for i in 0..seq.header().synths.max(1) {
        // 名前で音源を選ぶ（オプションはバイナリに入らないので、曲の設定から取る）
        let name = seq.synth_name(i).unwrap();
        let config = song.synths.iter().find(|c| c.name == name).unwrap();
        let channels = seq.synth_channels(i);
        rack.push(pikopiko::synth::create(
            pikopiko::synth::all(),
            config,
            SR,
            channels,
        ))
        .unwrap();
    }
    seq.route_rack(&mut rack).unwrap();
    let mut out = vec![[0.0f32; 2]; frames];
    for chunk in out.chunks_mut(333) {
        seq.render(&mut rack, chunk);
    }
    out
}

fn via_player(song: &Song, frames: usize) -> Vec<[f32; 2]> {
    let mut p = pikopiko::synth::player(std::sync::Arc::new(song.clone()), SR);
    let mut out = vec![[0.0f32; 2]; frames];
    p.render(&mut out);
    out
}

/// 組み合わせた曲もバイナリにでき、割り当て表で組んだ束を `Sequencer` で鳴らすと `Player` とサンプル単位で
/// 同じ音になる（範囲の外のトラックがある曲も）。
#[test]
fn binary_with_synth_table_matches_player() {
    for src in [MULTI, "#synth ay B-D\nB t150 o5 l8 c e g e\nD @1 o4 c2"] {
        let song = compile(src);
        let frames = SR as usize * 3;
        let a = via_player(&song, frames);
        let b = via_binary(&song, frames);
        if let Some(i) = (0..frames).find(|&i| a[i] != b[i]) {
            panic!("{i} フレーム目で食い違う: {:?} / {:?}\n{src}", a[i], b[i]);
        }
        assert!(a.iter().any(|f| f[0].abs() > 0.01));
    }
}

#[test]
fn synth_table_contents() {
    let song = compile(MULTI);
    let bytes = encode(&song).unwrap();
    let seq = Sequencer::<26>::new(&bytes, SR).unwrap();
    assert_eq!(seq.header().synths, 2);
    assert_eq!(seq.synth_name(0), Some("ay-3-8912"));
    assert_eq!(seq.synth_name(1), Some("basic"));
    assert_eq!(seq.synth_name(2), None);
    let map: Vec<Option<u8>> = (0..5).map(|t| seq.track_synth(t)).collect();
    assert_eq!(map, [Some(0), Some(0), Some(0), Some(1), Some(1)]);
    assert_eq!(seq.synth_channels(1), 2);
    // 範囲の外のトラックは、どの音源にも属さない
    let song = compile("#synth ay B-D\nB c");
    let bytes = encode(&song).unwrap();
    let seq = Sequencer::<26>::new(&bytes, SR).unwrap();
    assert_eq!(seq.header().synths, 1);
    assert_eq!(seq.track_synth(0), None);
    assert_eq!(seq.track_synth(1), Some(0));
}

/// 音源が 1 つでチャンネルがずれない曲は、表を書かない（今までと同じバイト列）。
#[test]
fn songs_without_ranges_have_no_synth_table() {
    let plain = encode(&compile("#synth ay\nA c\nB e")).unwrap();
    let ranged = encode(&compile("#synth ay A-C\nA c\nB e")).unwrap();
    assert_eq!(plain, ranged);
    let seq = Sequencer::<26>::new(&plain, SR).unwrap();
    assert_eq!(seq.header().synths, 0);
    assert_eq!(seq.synth_name(0), None);
    assert_eq!(seq.track_synth(1), Some(0));
}

/// 壊れた割り当て表は読まずに断る（音源の番号が音源の数以上）。
#[test]
fn broken_synth_table_is_refused() {
    let song = compile(MULTI);
    let mut bytes = encode(&song).unwrap();
    // 表の最後のトラックの番号（"basic" の直後から 5 バイト）を 3 にする
    let at = bytes
        .windows(5)
        .position(|w| w == b"basic")
        .map(|p| p + 5 + 4)
        .unwrap();
    assert_eq!(bytes[at], 1);
    bytes[at] = 3;
    assert!(matches!(
        Sequencer::<26>::new(&bytes, SR),
        Err(DecodeError::Header)
    ));
}

#[test]
fn info_lists_every_synth() {
    let info = pikopiko::report::info::describe_with(&compile(MULTI), pikopiko::synth::all());
    assert_eq!(info.synth, "ay-3-8912+basic");
}
