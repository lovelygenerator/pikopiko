#![cfg(feature = "voice")]
//! 歌う音源 `#synth voice` と歌詞 `#lyrics` の検査：音節の割り当て・診断・歌った音。

use pikopiko::synth::{self, voice::VOICE};
use pikopiko::{EventKind, Song};

const SR: u32 = 44_100;

fn compile(src: &str) -> (Option<Song>, Vec<pikopiko::Diagnostic>) {
    synth::compile(src)
}

fn codes(src: &str) -> Vec<String> {
    compile(src).1.iter().map(|d| d.code.to_string()).collect()
}

/// トラック `t` の `lyric` の値（音節の番号・つながるか・長さの tick）を、音符の前に入った順に。
fn lyrics_of(song: &Song, t: u8) -> Vec<(u8, bool, u32)> {
    let id = VOICE.param_index("lyric").unwrap() as u16;
    song.events
        .iter()
        .filter(|e| e.track == t)
        .filter_map(|e| match e.kind {
            EventKind::Param { id: i, value } if i == id => {
                Some(((value & 0xff) as u8, value & 0x100 != 0, value >> 9))
            }
            _ => None,
        })
        .collect()
}

/// 子音（なし k g t r n m s h y w の位置）と母音（a i u e o の位置）の音節の番号。
fn syl(c: u8, v: u8) -> u8 {
    1 + c * 5 + v
}

#[test]
fn syllables_go_to_notes_in_order_and_ties_keep_the_syllable() {
    let (song, diags) = compile("#synth voice\nA t120 o4 l4 c d & e f r g\n#lyrics A かえ るの");
    assert!(diags.is_empty(), "{diags:?}");
    let song = song.unwrap();
    let got = lyrics_of(&song, 0);
    // c=か d&e=え（つないだ e は音節を取らない） f=る g=の
    let q = pikopiko::PPQ;
    // c=か d&e=え（つないだ e は音節を取らない） f=る g=の。次の音節が隙間なく続き有声で始まればつながる
    assert_eq!(
        got,
        [
            (syl(1, 0), true, q),     // か → え（母音）
            (syl(0, 3), true, 2 * q), // え（2 拍）→ る（r は有声）
            (syl(4, 2), false, q),    // る → 休符をはさむ
            (syl(5, 4), false, q),    // の
        ]
    );
}

#[test]
fn loops_take_the_following_lyrics_and_romaji_matches_kana() {
    let a = compile("#synth voice\nA o4 l8 [c d]2\n#lyrics A かえるの")
        .0
        .unwrap();
    let b = compile("#synth voice\nA o4 l8 [c d]2\n#lyrics A ka e\n#lyrics A ru no")
        .0
        .unwrap();
    assert_eq!(lyrics_of(&a, 0), lyrics_of(&b, 0));
    assert_eq!(lyrics_of(&a, 0).len(), 4);
}

#[test]
fn lyric_errors_and_warnings() {
    // 小さい ぁぃぅぇぉ を使う音・ゔ・前に音節のない っ は歌えない
    assert_eq!(codes("#synth voice\nA c\n#lyrics A ふぁ"), ["E0235"]);
    assert_eq!(codes("#synth voice\nA c\n#lyrics A ヴ"), ["E0235"]);
    assert_eq!(codes("#synth voice\nA c\n#lyrics A っか"), ["E0235"]);
    assert_eq!(
        codes("#synth voice\nA c\n#lyrics A da"),
        Vec::<String>::new()
    );
    assert_eq!(codes("#synth voice\nA c\n#lyrics a か"), ["E0235"]);
    assert_eq!(codes("#synth voice\nA c\n#lyrics A"), ["E0235"]);
    assert_eq!(codes("#synth voice\nA c\n#lyrics A ーか"), ["E0235"]);
    assert_eq!(codes("A c\n#lyrics A か"), ["E0508"]);
    assert_eq!(codes("#synth voice\nA c\n#lyrics A かえ"), ["W0125"]);
    assert_eq!(codes("#synth voice\nA c d\n#lyrics A か"), ["W0125"]);
}

fn render(src: &str) -> Vec<f32> {
    let (song, diags) = compile(src);
    assert!(diags.iter().all(|d| !d.is_error()), "{diags:?}");
    synth::render(&song.unwrap(), SR, 0)
        .into_iter()
        .map(|[l, r]| (l + r) * 0.5)
        .collect()
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

#[test]
fn sings_with_rests_and_is_deterministic() {
    let src = "#synth voice\nA t120 @1 o4 l4 c d r e\n#lyrics A らららら";
    let x = render(src);
    assert_eq!(x, render(src), "同じ曲は同じ音");
    let beat = SR as usize / 2;
    let peak = x.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    assert!(peak > 0.1 && peak < 0.9, "最大値 {peak}");
    assert!(rms(&x[beat / 4..beat]) > 0.02, "1 拍目が鳴る");
    // 休符の後半（音が切れてから 0.3 秒より後）は静か
    assert!(rms(&x[2 * beat + beat * 7 / 10..3 * beat]) < 1e-4, "休符");
    assert!(
        rms(&x[3 * beat + beat / 4..4 * beat]) > 0.02,
        "休符の後も鳴る"
    );
}

#[test]
fn notes_follow_the_written_pitch() {
    // o4 a（440Hz）を「あ」で伸ばす：自己相関の山が 440Hz の周期にある
    let x = render("#synth voice\nA t60 @0 %vib=0 %jitter=0 o4 a1\n#lyrics A あ");
    let seg = &x[SR as usize..SR as usize * 2];
    let lag = |hz: f32| (SR as f32 / hz).round() as usize;
    let corr = |l: usize| -> f32 { seg.iter().zip(&seg[l..]).map(|(a, b)| a * b).sum() };
    let at = corr(lag(440.0));
    for other in [330.0, 392.0, 494.0, 587.0] {
        assert!(
            at > corr(lag(other)),
            "440Hz の周期より {other}Hz の周期が強い"
        );
    }
}

#[test]
fn volume_scales_the_voice() {
    let loud = render("#synth voice\nA t120 @0 o3 v15 c2\n#lyrics A あ");
    let soft = render("#synth voice\nA t120 @0 o3 v5 c2\n#lyrics A あ");
    let ratio = rms(&soft) / rms(&loud);
    assert!((ratio - 1.0 / 3.0).abs() < 0.02, "比 {ratio}");
}

/// 撥音 `ん` の番号（0 = m、1 = n、2 = ŋ、3 = 鼻にかかった母音）。
fn nasal(kind: u8) -> u8 {
    109 + kind
}

#[test]
fn sokuon_takes_no_note_and_marks_the_previous_syllable() {
    // 「がっこう」は 3 音節：が（促音の印つき）・こ・う
    let (song, diags) = compile("#synth voice\nA t120 o4 l4 c d e\n#lyrics A がっこう");
    assert!(diags.is_empty(), "{diags:?}");
    let q = pikopiko::PPQ;
    assert_eq!(
        lyrics_of(&song.unwrap(), 0),
        [
            (syl(2, 0) | 0x80, false, q), // が：閉鎖で切れるので次へつながない
            (syl(1, 4), true, q),         // こ → う（母音）
            (syl(0, 2), false, q),
        ]
    );
    // ローマ字の子音の重なりも同じ
    let a = compile("#synth voice\nA c d e\n#lyrics A gakkou")
        .0
        .unwrap();
    let b = compile("#synth voice\nA c d e\n#lyrics A ガッコウ")
        .0
        .unwrap();
    assert_eq!(lyrics_of(&a, 0), lyrics_of(&b, 0));
}

#[test]
fn hatsuon_takes_its_shape_from_the_next_syllable() {
    let (song, diags) = compile(
        "#synth voice\nA t120 o4 l8 c c c c c c c c c c c c\n#lyrics A さんま ほんだ まんが ほんや",
    );
    assert!(diags.is_empty(), "{diags:?}");
    let got: Vec<u8> = lyrics_of(&song.unwrap(), 0)
        .into_iter()
        .map(|(c, ..)| c)
        .collect();
    assert_eq!(
        [got[1], got[4], got[7], got[10]],
        [nasal(0), nasal(1), nasal(2), nasal(3)]
    );
    // 休符をはさむ（句の終わり）・最後の ん は鼻にかかった母音。行をまたいでも次の音節で決まる
    let got = |src: &str| -> Vec<u8> {
        let (song, diags) = compile(src);
        assert!(diags.is_empty(), "{diags:?}");
        lyrics_of(&song.unwrap(), 0)
            .into_iter()
            .map(|(c, ..)| c)
            .collect()
    };
    assert_eq!(
        got("#synth voice\nA c c r c\n#lyrics A ほんだ")[1],
        nasal(3)
    );
    assert_eq!(got("#synth voice\nA c c\n#lyrics A ほん")[1], nasal(3));
    assert_eq!(
        got("#synth voice\nA c c c\n#lyrics A ほん\n#lyrics A だ")[1],
        nasal(1)
    );
    // ローマ字の n・nn・n'
    let kana = got("#synth voice\nA c c c c\n#lyrics A こんや ん");
    assert_eq!(got("#synth voice\nA c c c c\n#lyrics A kon'ya n"), kana);
    assert_eq!(got("#synth voice\nA c c c c\n#lyrics A konnya nn"), kana);
}

#[test]
fn youon_and_voiced_sounds_are_one_note_each() {
    let (song, diags) = compile("#synth voice\nA c d e f g\n#lyrics A きゃ しゅ ちょ じゃ ぱ");
    assert!(diags.is_empty(), "{diags:?}");
    let got: Vec<u8> = lyrics_of(&song.unwrap(), 0)
        .into_iter()
        .map(|(c, ..)| c)
        .collect();
    // 拗音は 76 から（ky gy sh ch … j の行 × a u o）、ぱ は子音 p（14 番目）
    assert_eq!(
        got,
        [76, 76 + 2 * 3 + 1, 76 + 3 * 3 + 2, 76 + 10 * 3, syl(14, 0)]
    );
}

#[test]
fn sokuon_closes_the_end_of_the_previous_note_and_bursts_on_the_beat() {
    let level =
        |x: &[f32], a: f32, b: f32| rms(&x[(a * SR as f32) as usize..(b * SR as f32) as usize]);
    // 1 拍 0.5 秒。っ の閉鎖は 1 拍目の終わりの 80ms（0.42 秒から）
    let plain = render("#synth voice\nA t120 @0 o3 l4 c c r\n#lyrics A かか");
    let soku = render("#synth voice\nA t120 @0 o3 l4 c c r\n#lyrics A かっか");
    assert!(level(&plain, 0.43, 0.47) > 0.05, "っ がなければ声が続く");
    assert!(
        level(&soku, 0.43, 0.49) < 0.005,
        "っ の閉鎖 {}",
        level(&soku, 0.43, 0.49)
    );
    // 2 拍目：っ の後は拍の頭で破裂する（っ がなければ 45ms の閉鎖）
    assert!(
        level(&soku, 0.50, 0.515) > level(&plain, 0.50, 0.515) * 2.0,
        "{} {}",
        level(&soku, 0.50, 0.515),
        level(&plain, 0.50, 0.515)
    );
    // 句の終わりの「あっ」は声門で急に止め、余韻を残さない
    let ah = render("#synth voice\nA t120 @0 o3 l4 c r\n#lyrics A あっ");
    assert!(level(&ah, 0.3, 0.4) > 0.05);
    assert!(level(&ah, 0.43, 0.8) < 0.002);
}

#[test]
fn the_high_parameter_defaults_to_off() {
    let id = VOICE.param_index("high").unwrap();
    let info = &VOICE.params[id];
    assert_eq!((info.min, info.max, info.default), (0, 100, 0));
    // 0 は書かないのと同じ音
    let a = render("#synth voice\nA t120 @1 o5 l4 c e g\n#lyrics A あいう");
    let b = render("#synth voice\nA t120 @1 %high=0 o5 l4 c e g\n#lyrics A あいう");
    assert_eq!(a, b);
}
