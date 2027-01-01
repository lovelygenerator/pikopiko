use std::sync::Arc;

use pikopiko::synth::{self, ParamInfo, Synth, SynthConfig, SynthSpec};
use pikopiko::{compile, compile_with, render_to_vec, CompileOptions, EventKind, Player};

/// 表記上の tick（全音符 = 1920）から内部の tick への倍率。
const S: u64 = pikopiko::NOTATION_SCALE as u64;

const SR: u32 = 48_000;

fn codes(src: &str) -> Vec<&'static str> {
    pikopiko::compile_with_diagnostics(src)
        .1
        .iter()
        .map(|d| d.code)
        .collect()
}

fn falling_crossings(buf: &[[f32; 2]], ch: usize) -> usize {
    buf.windows(2)
        .filter(|w| w[0][ch] > 0.0 && w[1][ch] <= 0.0)
        .count()
}

fn peak(buf: &[[f32; 2]], ch: usize) -> f32 {
    buf.iter().map(|f| f[ch].abs()).fold(0.0, f32::max)
}

#[test]
fn default_synth_is_basic() {
    let s = compile("A c").unwrap();
    assert_eq!(s.primary_synth().name, "basic");
    assert_eq!(s.default_tone, 2);
}

#[test]
fn synth_directive_and_aliases() {
    let s = compile("#synth ay\nA c").unwrap();
    assert_eq!(s.primary_synth().name, "ay-3-8912");
    assert_eq!(s.primary_synth().get("clock"), Some("1773400"));
    assert_eq!(s.primary_synth().get("pan"), Some("mono"));
    assert_eq!(s.default_tone, 0);
    let s = compile("#synth ay-3-8912 clock=1000000 pan=abc\nA c").unwrap();
    assert_eq!(s.primary_synth().get_u32("clock"), Some(1_000_000));
    assert_eq!(s.primary_synth().get("pan"), Some("abc"));
    assert_eq!(
        compile("#synth ym2149\nA c")
            .unwrap()
            .primary_synth()
            .get("clock"),
        Some("2000000")
    );
}

#[test]
fn synth_errors() {
    assert_eq!(codes("#synth zx\nA c"), ["E0501"]);
    let d = compile("#synth ym2148\nA c").unwrap_err();
    assert_eq!(d[0].suggestion.as_deref(), Some("ym2149"));
    assert_eq!(codes("#synth\nA c"), ["E0501"]);
    assert_eq!(codes("#synth ay clock=abc\nA c"), ["E0502"]);
    assert_eq!(codes("#synth ay clock=1\nA c"), ["E0502"]);
    assert_eq!(codes("#synth ay pan=left\nA c"), ["E0502"]);
    assert_eq!(codes("#synth ay speed=2\nA c"), ["E0502"]);
    assert_eq!(codes("#synth ay pan=abc pan=acb\nA c"), ["E0502"]);
    assert_eq!(codes("#synth basic clock=1\nA c"), ["E0502"]);
    assert_eq!(codes("#synth ay\n#synth ay\nA c"), ["E0218"]);
}

#[test]
fn track_limit_per_synth() {
    assert!(codes("#synth ay\nA c\nB c\nC c").is_empty());
    let d = compile("#synth ay\nA c\nB c\nC c\nD c").unwrap_err();
    assert_eq!(d[0].code, "E0503");
    assert_eq!(d[0].span.line, 5);
}

#[test]
fn tones_per_synth() {
    assert!(codes("A @4 c").is_empty());
    assert_eq!(codes("#synth ay\nA @3 c"), ["E0505"]);
    assert!(codes("#synth ay\nA @0 c @1 c @2 c").is_empty());
}

#[test]
fn params_are_checked_against_the_synth() {
    assert!(codes("#synth ay\nA %env=1 %env_shape=13 %env_period=300 %noise=31 c").is_empty());
    assert_eq!(codes("#synth ay\nA %env=2 c"), ["E0301"]);
    assert_eq!(codes("#synth ay\nA %env_period=0 c"), ["E0301"]);
    let d = compile("#synth ay\nA %evn=1 c").unwrap_err();
    assert_eq!(d[0].code, "E0504");
    assert_eq!(d[0].suggestion.as_deref(), Some("%env=1"));
    assert_eq!(codes("A %env=1 c"), ["E0504"]); // basic にパラメータはない
}

/// 修正候補は打ち間違いに見えるものだけ。短い名前が綴りの近さだけで候補にならない
/// （`va` の `%pw` を AY に書いても、意味の違う `%pan` を案内しない）。
#[test]
fn param_suggestions_are_only_for_typos() {
    let suggestion = |src: &str| {
        let d = compile(src).unwrap_err();
        assert_eq!(d[0].code, "E0504", "{src}");
        d[0].suggestion.clone()
    };
    assert_eq!(suggestion("#synth ay\nA %pw=30 c"), None);
    assert_eq!(
        suggestion("#synth ay\nA %pna=3 c").as_deref(),
        Some("%pan=3")
    );
    assert_eq!(
        suggestion("#synth ay\nA %nosie=3 c").as_deref(),
        Some("%noise=3")
    );
    assert_eq!(
        suggestion("#synth ay\nA %envv=1 c").as_deref(),
        Some("%env=1")
    );
    // 候補の値は、そのパラメータの範囲に収める（そのまま直すと E0301 になる値を案内しない）
    assert_eq!(
        suggestion("#synth ay\nA %pann=110 c").as_deref(),
        Some("%pan=16")
    );
    assert_eq!(
        suggestion("#synth ay\nA %nosie=99 c").as_deref(),
        Some("%noise=31")
    );
    assert_eq!(
        suggestion("#synth ay\nA %env_perod=0 c").as_deref(),
        Some("%env_period=1")
    );
}

#[test]
fn param_syntax_errors() {
    assert_eq!(codes("#synth ay\nA %env c"), ["E0219"]);
    assert_eq!(codes("#synth ay\nA %=1 c"), ["E0219"]);
    assert_eq!(codes("#synth ay\nA %env=x c"), ["E0219"]);
}

#[test]
fn params_become_events() {
    let s = compile("#synth ay\nA %noise=7 c").unwrap();
    assert_eq!(s.events[0].kind, EventKind::Param { id: 3, value: 7 });
}

#[test]
fn warns_when_synth_cannot_reach_the_pitch() {
    // クロック 1.7734MHz の AY は 27Hz 付近より低い音を出せない
    let (song, d) = pikopiko::compile_with_diagnostics("#synth ay\nA o0 c o4 c");
    assert!(song.is_some());
    assert_eq!(d.iter().map(|d| d.code).collect::<Vec<_>>(), ["W0501"]);
    assert!(codes("A o0 c").is_empty());
}

#[test]
fn ay_pitch_is_quantized_like_the_real_synth() {
    // o4a: 周期 = round(1773400 / (16 × 440)) = 252 → 439.8Hz
    let v = render_to_vec(&compile("#synth ay\nA t60 o4 a").unwrap(), SR);
    let n = falling_crossings(&v, 0);
    assert!((438..=441).contains(&n), "{n}");
    // o8c (4186Hz): 周期 26 → 4263Hz。理想の高さからずれる
    let v = render_to_vec(&compile("#synth ay\nA t60 o8 c").unwrap(), SR);
    let n = falling_crossings(&v, 0);
    assert!((4255..=4270).contains(&n), "{n}");
}

#[test]
fn ay_volume_is_logarithmic() {
    let loud = render_to_vec(&compile("#synth ay\nA v15 c").unwrap(), SR);
    let mid = render_to_vec(&compile("#synth ay\nA v12 c").unwrap(), SR);
    // v12 は約 0.49（線形なら 0.8）
    let r = peak(&mid, 0) / peak(&loud, 0);
    assert!((0.45..0.55).contains(&r), "{r}");
}

#[test]
fn ay_noise_and_mix_are_deterministic() {
    let src = "#synth ay\nA @1 o5 l8 c d e\nB @2 o3 c2\nC %noise=3 @1 c4";
    let a = render_to_vec(&compile(src).unwrap(), SR);
    let b = render_to_vec(&compile(src).unwrap(), SR);
    assert_eq!(a, b);
    assert!(peak(&a, 0) > 0.05);
}

#[test]
fn ay_hardware_envelope_decays() {
    // 形 0（減衰して無音）、周期 700 → 1周期 = 256 × 700 / 1773400 ≈ 0.1 秒
    let v = render_to_vec(
        &compile("#synth ay\nA %env=1 %env_shape=0 %env_period=700 o5 c2").unwrap(),
        SR,
    );
    let early = peak(&v[..SR as usize / 100], 0);
    let late = peak(&v[SR as usize * 15 / 100..SR as usize * 30 / 100], 0);
    assert!(early > 0.1, "{early}");
    assert!(late < 0.01, "{late}");
}

#[test]
fn ay_envelope_repeats_with_shape_8() {
    let v = render_to_vec(
        &compile("#synth ay\nA %env=1 %env_shape=8 %env_period=700 o5 c2").unwrap(),
        SR,
    );
    let late = peak(&v[SR as usize * 15 / 100..SR as usize * 30 / 100], 0);
    assert!(late > 0.1, "{late}");
}

#[test]
fn ym_envelope_works() {
    let v = render_to_vec(
        &compile("#synth ym2149\nA %env=1 %env_shape=12 %env_period=500 o5 c2").unwrap(),
        SR,
    );
    assert!(peak(&v, 0) > 0.1);
}

#[test]
fn ay_stereo_pan() {
    let v = render_to_vec(&compile("#synth ay pan=abc\nA o5 c\nB r\nC r").unwrap(), SR);
    assert!(peak(&v, 0) > 0.1);
    assert_eq!(peak(&v, 1), 0.0);
    let v = render_to_vec(&compile("#synth ay pan=acb\nA r\nB o5 c\nC r").unwrap(), SR);
    assert_eq!(peak(&v, 0), 0.0);
    assert!(peak(&v, 1) > 0.1);
}

#[test]
fn ay_mute_and_solo() {
    let src = "#synth ay\nA o4 c1\nB o5 e1";
    let only_a = render_to_vec(&compile("#synth ay\nA o4 c1\nB r1").unwrap(), SR);
    let mut p = Player::new(Arc::new(compile(src).unwrap()), SR);
    p.handle(pikopiko::Command::SetSolo(Some(0)));
    let mut buf = vec![[0.0; 2]; 4800];
    p.render(&mut buf);
    assert_eq!(&buf[..], &only_a[..4800]);
}

#[test]
fn ay_seek_restores_params() {
    let src = "#synth ay\nA %env=1 %env_shape=8 %env_period=200 o5 c4 c4";
    let mut p = Player::new(Arc::new(compile(src).unwrap()), SR);
    p.handle(pikopiko::Command::Seek(480 * S));
    let mut buf = vec![[0.0; 2]; SR as usize / 4];
    p.render(&mut buf);
    // エンベロープが有効なまま鳴る（固定音量 v12 より大きい振幅にもなる）
    assert!(peak(&buf, 0) > 0.1);
}

#[test]
fn describe_reports_synth() {
    let info = pikopiko::describe(&compile("#synth ay\nA @1 c").unwrap());
    assert_eq!(info.synth, "ay-3-8912");
    assert_eq!(info.tracks[0].tones, [1]);
    let info = pikopiko::describe(&compile("#synth ay\nA c").unwrap());
    assert_eq!(info.tracks[0].tones, [0]);
}

/// 独自の音源：DC を出すだけの単純なもの。
struct Dc {
    on: [bool; 2],
    level: u32,
}

impl Synth for Dc {
    fn channels(&self) -> usize {
        2
    }
    fn reset(&mut self) {
        self.on = [false; 2];
        self.level = 1;
    }
    fn set_tone(&mut self, _: usize, _: u8) {}
    fn set_param(&mut self, _: usize, _: u8, v: u32) {
        self.level = v;
    }
    fn note_on(&mut self, ch: usize, _: u8, _: u8) {
        self.on[ch] = true;
    }
    fn note_off(&mut self, ch: usize) {
        self.on[ch] = false;
    }
    fn set_volume(&mut self, _: usize, _: u8) {}
    fn set_pitch(&mut self, _: usize, _: i32) {}
    fn next(&mut self, audible: u32) -> [f32; 2] {
        let mut s = 0.0;
        for (i, on) in self.on.iter().enumerate() {
            if *on && audible & (1 << i) != 0 {
                s += self.level as f32 / 10.0;
            }
        }
        [s, s]
    }
}

const DC: SynthSpec = SynthSpec::new("dc", 2, |_: &SynthConfig, _, _| {
    Box::new(Dc {
        on: [false; 2],
        level: 1,
    })
})
.with_params(&[ParamInfo::new("level", 0, 10, 1)]);

#[test]
fn custom_synth_plugs_in() {
    let mut synths: Vec<&SynthSpec> = synth::BUILTIN.to_vec();
    synths.push(&DC);
    let opts = CompileOptions::default().with_synths(&synths);
    let (song, d) = compile_with("#synth dc\nA %level=5 c", &opts);
    assert!(d.is_empty(), "{d:?}");
    let song = Arc::new(song.unwrap());
    let mut p = Player::with_spec(song, SR, &DC);
    let mut buf = [[0.0f32; 2]; 4];
    p.render(&mut buf);
    assert_eq!(buf, [[0.5; 2]; 4]);
    // 既定の一覧には入っていない
    assert_eq!(codes("#synth dc\nA c"), ["E0501"]);
}

#[test]
fn ay_param_numbers_match_the_runtime_crate() {
    let spec = &pikopiko::synth::AY_3_8912;
    use pikopiko_runtime::synth::ay::param;
    assert_eq!(spec.param_index("env"), Some(param::ENV as usize));
    assert_eq!(
        spec.param_index("env_shape"),
        Some(param::ENV_SHAPE as usize)
    );
    assert_eq!(
        spec.param_index("env_period"),
        Some(param::ENV_PERIOD as usize)
    );
    assert_eq!(spec.param_index("noise"), Some(param::NOISE as usize));
    assert_eq!(pikopiko::synth::YM2149.params, spec.params);
    assert_eq!(
        spec.options
            .iter()
            .find(|o| o.name == "clock")
            .unwrap()
            .default,
        pikopiko_runtime::synth::ay::DEFAULT_CLOCK_HZ.to_string()
    );
}

fn render(src: &str) -> Vec<[f32; 2]> {
    render_to_vec(&compile(src).unwrap(), SR)
}

#[test]
fn pan_center_is_the_same_as_mono() {
    for synth in ["", "#synth ay\n", "#synth ym2149\n"] {
        let plain = render(&format!("{synth}A o5 l8 c e g\nB o3 c2"));
        let centered = render(&format!("{synth}A %pan=8 o5 l8 c e g\nB %pan=8 o3 c2"));
        assert_eq!(plain, centered, "{synth}");
        assert!(plain.iter().all(|f| f[0] == f[1]));
    }
}

#[test]
fn pan_moves_sound_left_and_right() {
    for synth in ["", "#synth ay\n"] {
        let left = render(&format!("{synth}A %pan=0 o5 c"));
        assert!(peak(&left, 0) > 0.05);
        assert_eq!(peak(&left, 1), 0.0, "{synth}");
        let right = render(&format!("{synth}A %pan=16 o5 c"));
        assert_eq!(peak(&right, 0), 0.0, "{synth}");
        assert!(peak(&right, 1) > 0.05);
        // 4 = 左は 1.0 倍のまま、右は半分（バランス方式）
        let mid = render(&format!("{synth}A %pan=4 o5 c"));
        assert!(mid.iter().all(|f| f[1] == f[0] * 0.5), "{synth}");
    }
}

#[test]
fn pan_option_sets_initial_positions_and_pan_param_overrides() {
    // abc: A = 0（左）。%pan=16 で右へ
    let v = render("#synth ay pan=abc\nA %pan=16 o5 c\nB r\nC r");
    assert_eq!(peak(&v, 0), 0.0);
    assert!(peak(&v, 1) > 0.05);
    // acb: B = 16（右）
    let v = render("#synth ay pan=acb\nA r\nB o5 c\nC r");
    assert_eq!(peak(&v, 0), 0.0);
    // 中央のチャンネルは左右に同じ音
    let v = render("#synth ay pan=abc\nA r\nB o5 c\nC r");
    assert!(v.iter().all(|f| f[0] == f[1]));
}

#[test]
fn pan_changes_mid_song() {
    let v = render("A t60 %pan=0 o5 c4 %pan=16 c4");
    let half = SR as usize;
    assert_eq!(peak(&v[..half], 1), 0.0);
    assert_eq!(peak(&v[half + 10..], 0), 0.0);
}

#[test]
fn pan_range_is_checked() {
    assert_eq!(codes("A %pan=17 c"), ["E0301"]);
    assert_eq!(codes("#synth ay\nA %pan=17 c"), ["E0301"]);
    assert!(codes("A %pan=0 c %pan=16 d").is_empty());
}

#[test]
fn pan_param_numbers() {
    assert_eq!(
        pikopiko::synth::AY_3_8912.param_index("pan"),
        Some(pikopiko_runtime::synth::ay::param::PAN as usize)
    );
    assert_eq!(
        pikopiko::synth::BASIC.param_index("pan"),
        Some(pikopiko::synth::basic_param::PAN as usize)
    );
}

/// `synth::create` は一覧の中から作り、見つからなければ `basic` で作る。
/// `render_to_vec_looped_with` は内蔵音源では `render_to_vec_looped` と同じ音になる。
#[test]
fn create_from_list_and_render_looped_with() {
    let song = pikopiko::compile("#synth ay\nA t240 c4 * d4").unwrap();
    let synth = synth::create(
        synth::BUILTIN,
        song.primary_synth(),
        8000,
        song.tracks.len(),
    );
    let a = pikopiko::render_to_vec_looped_with(&song, 8000, synth, 2);
    assert_eq!(a, pikopiko::render_to_vec_looped(&song, 8000, 2));
    // 一覧に無い音源は basic で作る
    let only_basic: [&SynthSpec; 1] = [&synth::BASIC];
    let synth = synth::create(&only_basic, song.primary_synth(), 8000, song.tracks.len());
    let b = pikopiko::render_to_vec_looped_with(&song, 8000, synth, 0);
    assert_eq!(b.len(), render_to_vec(&song, 8000).len());
    assert_ne!(b, render_to_vec(&song, 8000), "ay ではなく basic で鳴る");
}

/// テンポと余韻を記録するテスト用音源（`set_tempo` / `tail_frames`）。
struct TempoTail {
    tempos: Arc<std::sync::Mutex<Vec<u32>>>,
    tail: u32,
}

impl Synth for TempoTail {
    fn channels(&self) -> usize {
        1
    }
    fn reset(&mut self) {}
    fn set_tone(&mut self, _: usize, _: u8) {}
    fn set_param(&mut self, _: usize, _: u8, _: u32) {}
    fn note_on(&mut self, _: usize, _: u8, _: u8) {}
    fn note_off(&mut self, _: usize) {}
    fn set_volume(&mut self, _: usize, _: u8) {}
    fn set_pitch(&mut self, _: usize, _: i32) {}
    fn next(&mut self, _: u32) -> [f32; 2] {
        [0.25, 0.25]
    }
    fn set_tempo(&mut self, bpm_milli: u32) {
        self.tempos.lock().unwrap().push(bpm_milli);
    }
    fn tail_frames(&self) -> u32 {
        self.tail
    }
}

fn tempo_tail(tail: u32) -> (Box<dyn Synth>, Arc<std::sync::Mutex<Vec<u32>>>) {
    let tempos = Arc::new(std::sync::Mutex::new(Vec::new()));
    let synth = TempoTail {
        tempos: tempos.clone(),
        tail,
    };
    (Box::new(synth), tempos)
}

#[test]
fn player_tells_the_synth_the_tempo() {
    let song = Arc::new(compile("A t150 c4 t90 d4").unwrap());
    let (synth, tempos) = tempo_tail(0);
    let mut p = Player::with_synth(song, SR, synth);
    // 作った時点では既定のテンポ（120）、曲の頭で 150、途中で 90
    assert_eq!(*tempos.lock().unwrap(), [120_000]);
    let mut buf = vec![[0.0f32; 2]; SR as usize];
    p.render(&mut buf);
    assert_eq!(*tempos.lock().unwrap(), [120_000, 150_000, 90_000]);
    // テンポ倍率を掛けた値を知らせる。変わらなければ呼ばない
    p.handle(pikopiko::Command::SetTempoScale(1.5));
    p.handle(pikopiko::Command::SetTempoScale(1.5));
    assert_eq!(tempos.lock().unwrap().last(), Some(&135_000));
    assert_eq!(tempos.lock().unwrap().len(), 4);
    // シークすると、戻り先のテンポを知らせ直す
    p.handle(pikopiko::Command::Seek(0));
    assert_eq!(tempos.lock().unwrap().last(), Some(&180_000));
}

#[test]
fn player_plays_the_synth_tail_after_the_song() {
    let song = compile("A t240 c4").unwrap();
    let plain = render_to_vec(&song, 8000).len();
    let (synth, _) = tempo_tail(300);
    let out = pikopiko::render_to_vec_with(&song, 8000, synth);
    assert_eq!(out.len(), plain + 300);
    assert!(out[plain..].iter().all(|f| *f == [0.25, 0.25]));

    // 余韻の間は終わっていない。鳴り終わったら終わる
    let (synth, _) = tempo_tail(300);
    let mut p = Player::with_synth(Arc::new(song), 8000, synth);
    let mut buf = vec![[0.0f32; 2]; plain + 100];
    p.render(&mut buf);
    assert!(!p.is_finished());
    let mut rest = vec![[0.0f32; 2]; 300];
    p.render(&mut rest);
    assert!(p.is_finished());
    assert_eq!(rest[199], [0.25, 0.25]);
    assert_eq!(rest[200], [0.0, 0.0]);
    // 余韻の途中でも Play で頭から鳴らし直せる
    p.handle(pikopiko::Command::Play);
    assert!(!p.is_finished());
    assert_eq!(p.position(), 0);
}

/// `synth::ALL` は内蔵の 4 つの後に、機能で入れた拡張音源を `va`・`sfx`・`sfx-hd`・`voice` の順に並べる。
#[test]
fn all_lists_builtin_then_enabled_extensions() {
    let names: Vec<&str> = synth::ALL.iter().map(|s| s.name).collect();
    let mut expected: Vec<&str> = synth::BUILTIN.iter().map(|s| s.name).collect();
    if cfg!(feature = "sn76489") {
        expected.push("sn76489");
    }
    if cfg!(feature = "apu2a03") {
        expected.push("2a03");
    }
    if cfg!(feature = "scc") {
        expected.push("scc");
    }
    if cfg!(feature = "dmg") {
        expected.push("dmg");
    }
    if cfg!(feature = "fm4") {
        expected.push("fm4");
    }
    if cfg!(feature = "pcm") {
        expected.push("pcm");
    }
    if cfg!(feature = "va") {
        expected.push("va");
    }
    if cfg!(feature = "sfx") {
        expected.push("sfx");
    }
    if cfg!(feature = "sfx-hd") {
        expected.push("sfx-hd");
    }
    if cfg!(feature = "voice") {
        expected.push("voice");
    }
    assert_eq!(names, expected);
    // compile と render は ALL の音源を選べる
    let (song, d) = synth::compile("#synth basic\nA c4");
    assert!(d.is_empty(), "{d:?}");
    assert!(!synth::render(&song.unwrap(), 8000, 0).is_empty());
}

/// パラメータ番号は 2 ページ（0〜255 と 256〜511、バイナリでは可変長整数）に収まる。
/// 超えると `EventKind::Param` の番号が音源の口に届かない。
#[test]
fn every_synth_fits_the_two_param_pages() {
    for spec in pikopiko::synth::ALL.iter() {
        assert!(
            spec.params.len() <= 2 * usize::from(pikopiko_runtime::PARAM_PAGE),
            "{} のパラメータが多すぎる",
            spec.name
        );
    }
}

/// `#synth` を書かない曲は、選べる音源の一覧に `basic` があれば `basic`、なければ一覧の先頭。
#[test]
fn default_synth_is_basic_or_the_first_of_the_list() {
    let pick = |list: &[&SynthSpec]| {
        let opts = CompileOptions::default().with_synths(list);
        compile_with("A c", &opts)
            .0
            .unwrap()
            .primary_synth()
            .name
            .clone()
    };
    assert_eq!(pick(&[&synth::AY_3_8912, &synth::BASIC]), "basic");
    assert_eq!(pick(&[&synth::AY_3_8912, &synth::BUZZER]), "ay-3-8912");
    assert_eq!(pick(&[&synth::BUZZER]), "buzzer");
}

/// 絞った一覧で `Player` を作る（`player_with`）。一覧にない音源は `missing_synths` で分かる。
#[test]
fn player_with_uses_the_given_list() {
    let list: &[&SynthSpec] = &[&synth::AY_3_8912];
    let opts = CompileOptions::default().with_synths(list);
    let song = Arc::new(compile_with("A t200 o5 c8 e8", &opts).0.unwrap());
    assert!(synth::missing_synths(list, &song).is_empty());
    assert_eq!(
        synth::missing_synths(&[&synth::BASIC], &song),
        ["ay-3-8912"]
    );
    let render = |mut p: Player| {
        let mut out = vec![[0.0f32; 2]; 4000];
        p.render(&mut out);
        out
    };
    let want = render(Player::new(song.clone(), SR));
    assert!(render(synth::player_with(list, song.clone(), SR)) == want);
    // 一覧にない音源は basic で鳴る（音が違う）
    assert!(render(synth::player_with(&[&synth::BASIC], song, SR)) != want);
}
