use std::sync::Arc;

use pikopiko::{compile, describe, render_to_vec, Command, Player, Span, SynthVoice, Voice};

/// 表記上の tick（全音符 = 1920）から内部の tick への倍率。
const S: u64 = pikopiko::NOTATION_SCALE as u64;

const SR: u32 = 48_000;

fn player(src: &str) -> Player {
    Player::new(Arc::new(compile(src).unwrap()), SR)
}

/// 正の値から負の値へ変わる回数（矩形波の周期数の目安）。
fn falling_crossings(buf: &[[f32; 2]]) -> usize {
    buf.windows(2)
        .filter(|w| w[0][0] > 0.0 && w[1][0] <= 0.0)
        .count()
}

#[test]
fn rendered_length_matches_tempo() {
    // t120 の4分音符4つ = 2秒
    let v = render_to_vec(&compile("A t120 c c c c").unwrap(), SR);
    assert_eq!(v.len(), 2 * SR as usize);
}

#[test]
fn long_songs_do_not_drift() {
    // t97 は 1tick あたりのサンプル数が割り切れない。4分音符 970 個 = 600 秒ちょうど
    let s = compile("A t97 [r4]250 [r4]250 [r4]250 [r4]220").unwrap();
    let mut p = Player::new(Arc::new(s), 44_100);
    let mut buf = vec![[0.0f32; 2]; 44_100];
    let mut frames = 0usize;
    while !p.is_finished() {
        p.render(&mut buf);
        frames += buf.len();
    }
    let v = render_to_vec(p.song(), 44_100);
    assert_eq!(v.len(), 600 * 44_100);
    assert!(frames >= v.len());
}

#[test]
fn long_songs_with_fractional_tempo_do_not_drift() {
    // t112.5 の4分音符は 8/15 秒で、1tick あたりのサンプル数は割り切れない。
    // 4分音符 1125 個 = 600 秒ちょうど
    let s = compile("A t112.5 [r4]250 [r4]250 [r4]250 [r4]250 [r4]125").unwrap();
    let mut p = Player::new(Arc::new(s), 44_100);
    let mut buf = vec![[0.0f32; 2]; 1000];
    let mut frames = 0usize;
    while !p.is_finished() {
        p.render(&mut buf);
        frames += buf.len();
    }
    let v = render_to_vec(p.song(), 44_100);
    assert_eq!(v.len(), 600 * 44_100);
    assert!(frames >= v.len());
}

#[test]
fn long_songs_with_tempo_ramps_do_not_drift() {
    // 全音符かけて t120 → t80 に落とす加速・減速を 100 回くり返す（約 10 分）。
    // 段は 32 分音符ごとで、k 段目のテンポは 120 − 40 × k / 32（= 120 − 1.25 × k）BPM。`t` の小数は第 2 位までなので、段のテンポも書ける値にした。
    // 同じテンポを `t` で書き並べた曲と、長さがサンプル単位で同じになる
    let ramp = compile("A [t120 t80,1 r1]100").unwrap();
    let steps: String = (0..32)
        .map(|k| {
            let milli = 120_000 - 1_250 * k;
            format!("t{}.{:02} r32 ", milli / 1000, milli % 1000 / 10)
        })
        .collect();
    let written = compile(&format!("A [{steps}]100")).unwrap();
    let a = render_to_vec(&ramp, 44_100);
    let b = render_to_vec(&written, 44_100);
    assert_eq!(a.len(), b.len());

    // 理論上の長さ：1 段（32 分音符）は 60 / テンポ / 8 秒
    let secs: f64 = (0..32)
        .map(|k| 60.0 / ((120_000 - 1_250 * k) as f64 / 1000.0) / 8.0)
        .sum::<f64>()
        * 100.0;
    let expected = secs * 44_100.0;
    assert!(
        (a.len() as f64 - expected).abs() <= 1.0,
        "{} samples, expected {expected}",
        a.len()
    );

    // 小さいブロックに分けて鳴らしても同じ長さで終わる
    let mut p = Player::new(Arc::new(ramp), 44_100);
    let mut buf = vec![[0.0f32; 2]; 999];
    let mut frames = 0usize;
    while !p.is_finished() {
        p.render(&mut buf);
        frames += buf.len();
    }
    assert!(frames >= a.len() && frames < a.len() + buf.len());
}

#[test]
fn frequency_of_a4_is_440hz() {
    let v = render_to_vec(&compile("A t60 o4 a4").unwrap(), SR); // 1秒
    let n = falling_crossings(&v);
    assert!((439..=441).contains(&n), "crossings = {n}");
}

#[test]
fn octave_up_doubles_frequency() {
    let lo = falling_crossings(&render_to_vec(&compile("A t60 o3 a").unwrap(), SR));
    let hi = falling_crossings(&render_to_vec(&compile("A t60 o4 a").unwrap(), SR));
    assert!((hi as i64 - 2 * lo as i64).abs() <= 2, "{lo} {hi}");
}

#[test]
fn amplitude_follows_volume() {
    let full = render_to_vec(&compile("A v15 c").unwrap(), SR);
    let half = render_to_vec(&compile("A v5 c").unwrap(), SR);
    let peak = |b: &[[f32; 2]]| b.iter().map(|f| f[0].abs()).fold(0.0f32, f32::max);
    assert!((peak(&full) - 0.25).abs() < 1e-6);
    assert!((peak(&half) - 0.25 / 3.0).abs() < 1e-6);
}

#[test]
fn all_tones_produce_sound_and_are_deterministic() {
    for tone in 0..5 {
        let src = format!("A @{tone} o4 l8 cdefgab");
        let a = render_to_vec(&compile(&src).unwrap(), SR);
        let b = render_to_vec(&compile(&src).unwrap(), SR);
        assert_eq!(a, b, "tone {tone} is not deterministic");
        assert!(a.iter().any(|f| f[0] != 0.0), "tone {tone} is silent");
        assert!(a.iter().all(|f| f[0] == f[1]));
    }
}

#[test]
fn rests_are_silent() {
    let v = render_to_vec(&compile("A r4 c4").unwrap(), SR);
    assert!(v[..SR as usize / 2].iter().all(|f| f[0] == 0.0));
}

#[test]
fn mute_and_solo() {
    let src = "A o4 c1\nB o5 c1";
    let both = render_to_vec(&compile(src).unwrap(), SR);
    let a_only = render_to_vec(&compile("A o4 c1\nB r1").unwrap(), SR);
    let mut p = player(src);
    p.handle(Command::SetMute {
        track: 1,
        muted: true,
    });
    let mut buf = vec![[0.0; 2]; 4800];
    p.render(&mut buf);
    assert_eq!(&buf[..], &a_only[..4800]);
    assert_ne!(&buf[..], &both[..4800]);

    let mut p = player(src);
    p.handle(Command::SetSolo(Some(0)));
    p.render(&mut buf);
    assert_eq!(&buf[..], &a_only[..4800]);
}

#[test]
fn pause_outputs_silence_and_keeps_position() {
    let mut p = player("A c1");
    let mut buf = vec![[0.0; 2]; 1000];
    p.render(&mut buf);
    let pos = p.position();
    p.handle(Command::Pause);
    p.render(&mut buf);
    assert!(buf.iter().all(|f| f[0] == 0.0));
    assert_eq!(p.position(), pos);
    p.handle(Command::Play);
    p.render(&mut buf);
    assert!(p.position() > pos);
}

#[test]
fn finishes_and_restarts() {
    let mut p = player("A c16");
    let mut buf = vec![[0.0; 2]; SR as usize];
    p.render(&mut buf);
    assert!(p.is_finished());
    assert!(buf[SR as usize - 1][0] == 0.0);
    p.handle(Command::Play);
    assert!(!p.is_finished());
}

#[test]
fn looping_wraps_around() {
    let mut p = player("A c16");
    p.handle(Command::SetLooping(true));
    let mut buf = vec![[0.0; 2]; SR as usize];
    p.render(&mut buf);
    assert!(!p.is_finished());
    assert!(buf[SR as usize - 100..].iter().any(|f| f[0] != 0.0) || p.position() < 120);
}

#[test]
fn tempo_scale_changes_speed() {
    let mut p = player("A c1 c1");
    p.handle(Command::SetTempoScale(2.0));
    let mut buf = vec![[0.0; 2]; SR as usize * 2 + 10];
    p.render(&mut buf);
    assert!(p.is_finished()); // 4秒の曲が2秒で終わる
}

#[test]
fn seek_restores_tone_and_tempo() {
    let src = "A t60 @3 c4 @0 c4 c4";
    let full = render_to_vec(&compile(src).unwrap(), SR);
    let mut p = player(src);
    p.handle(Command::Seek(960 * S));
    let mut buf = vec![[0.0; 2]; SR as usize];
    p.render(&mut buf);
    // 3つ目の音（@0、t60）は1秒で、通常再生の3秒目と波形が同じ高さ・長さになる
    assert_eq!(p.position(), 1440 * S);
    let peak = |b: &[[f32; 2]]| b.iter().map(|f| f[0]).fold(f32::MIN, f32::max);
    assert_eq!(peak(&buf), peak(&full[2 * SR as usize..]));
    assert!(p.is_finished() || p.position() >= 1440 * S);
}

#[test]
fn range_playback() {
    let mut p = player("A l4 c d e f");
    p.handle(Command::SetRange {
        start: 480 * S,
        end: Some(960 * S),
    });
    let mut buf = vec![[0.0; 2]; SR as usize];
    p.render(&mut buf);
    assert!(p.is_finished());
    // 4分音符1つ分（0.5秒）だけ鳴る
    let sounding = buf.iter().filter(|f| f[0] != 0.0).count();
    assert!(sounding > SR as usize / 2 - 100 && sounding <= SR as usize / 2);
}

#[test]
fn sounding_spans_follow_playback() {
    let mut p = player("A c4 d4\nB r4 e4");
    let mut buf = [[0.0; 2]; 10];
    p.render(&mut buf);
    assert_eq!(p.sounding_spans(), &[Span::new(1, 3, 2)]);
    let mut big = vec![[0.0; 2]; SR as usize / 2];
    p.render(&mut big);
    let spans = p.sounding_spans();
    assert_eq!(spans.len(), 2);
    assert!(spans.contains(&Span::new(1, 6, 2)));
    assert!(spans.contains(&Span::new(2, 6, 2)));
}

#[test]
fn empty_song_is_finished_immediately() {
    let p = player("");
    assert!(p.is_finished());
    assert!(render_to_vec(p.song(), SR).is_empty());
}

#[test]
fn describe_reports_summary() {
    let s = compile("A t150 @1 o4 l8 c e g >c\nB @3 o2 c1\nC r1").unwrap();
    let info = describe(&s);
    assert_eq!(info.tracks.len(), 3);
    assert_eq!(info.tempos, [150.0]);
    let a = &info.tracks[0];
    assert_eq!(a.note_count, 4);
    assert_eq!(a.lowest_note.as_deref(), Some("o4c"));
    assert_eq!(a.highest_note.as_deref(), Some("o5c"));
    assert_eq!(a.tones, [1]);
    assert_eq!(info.tracks[1].tones, [3]);
    assert_eq!(info.tracks[2].note_count, 0);
    assert!(info.tracks[2].tones.is_empty());
    // 全音符 1 つ = 4拍、t150 で 1.6 秒
    assert!((info.duration_secs - 1.6).abs() < 1e-9);
}

#[test]
fn describe_with_decimal_tempo_and_ramp() {
    // 加速・減速の途中の段は並べず、着いた先だけ
    let info = describe(&compile("A t128.5 c4 t60,1 c1 c4").unwrap());
    assert_eq!(info.tempos, [128.5, 60.0]);
    // 繰り返しの中のテンポは 1 つにまとまる
    let info = describe(&compile("A [t90 c t140 c]3").unwrap());
    assert_eq!(info.tempos, [90.0, 140.0]);
    // 演奏時間：1拍目は t120 で 0.5 秒、そこから 4 拍は 120 → 60 の段（32 区間）
    let s = compile("A t120 c4 t60,1 c1").unwrap();
    let want: f64 = 0.5
        + (0..32)
            .map(|k| 0.125 * 60.0 / (120.0 - 60.0 * k as f64 / 32.0))
            .sum::<f64>();
    assert!((describe(&s).duration_secs - want).abs() < 1e-6);
    // 実際に鳴らした長さとも合う
    let frames = render_to_vec(&s, SR).len() as f64 / SR as f64;
    assert!((frames - want).abs() < 0.01, "{frames} / {want}");
}

#[test]
fn describe_with_tempo_change() {
    let s = compile("A c4 t60 c4").unwrap();
    let info = describe(&s);
    assert_eq!(info.tempos, [120.0, 60.0]);
    assert!((info.duration_secs - 1.5).abs() < 1e-9);
    let v = render_to_vec(&s, SR);
    assert_eq!(v.len(), (1.5 * SR as f64) as usize);
}

#[test]
fn custom_voice() {
    struct Dc(bool);
    impl pikopiko::Voice for Dc {
        fn set_tone(&mut self, _: u8) {}
        fn note_on(&mut self, _: u8, _: u8) {
            self.0 = true;
        }
        fn note_off(&mut self) {
            self.0 = false;
        }
        fn set_volume(&mut self, _: u8) {}
        fn next(&mut self) -> f32 {
            if self.0 {
                0.5
            } else {
                0.0
            }
        }
    }
    let (mut p, warnings) = Player::with_voices(Arc::new(compile("A c").unwrap()), SR, |_| {
        Box::new(Dc(false))
    });
    assert!(warnings.is_empty());
    let mut buf = [[0.0; 2]; 4];
    p.render(&mut buf);
    assert_eq!(buf, [[0.5; 2]; 4]);
}

/// 音の高さをずらせない独自の音源（`set_pitch` を実装していない）。
struct Mono;
impl Voice for Mono {
    fn set_tone(&mut self, _: u8) {}
    fn note_on(&mut self, _: u8, _: u8) {}
    fn note_off(&mut self) {}
    fn set_volume(&mut self, _: u8) {}
    fn next(&mut self) -> f32 {
        0.0
    }
}

fn voice_warnings(src: &str, make: impl FnMut(u8) -> Box<dyn Voice>) -> Vec<(&'static str, u32)> {
    let (_, w) = Player::with_voices(Arc::new(compile(src).unwrap()), SR, make);
    w.iter().map(|d| (d.code, d.span.line)).collect()
}

#[test]
fn with_voices_warns_pitch_effects_once_per_track() {
    let src = "@vib w = 0 50 30\n@detune d = 10\nA @vib w c d\nB c ep d e\nC {c e}4 {e g}4\nD c d";
    let w = voice_warnings(src, |_| Box::new(Mono));
    assert_eq!(w, [("W0109", 3), ("W0109", 4), ("W0109", 5)]);
    // 対応している音源（内蔵の SynthVoice）なら警告しない
    let w = voice_warnings(src, |_| Box::new(SynthVoice::new(SR)));
    assert!(w.is_empty());
    // トラックごとに音源を見る
    let w = voice_warnings(src, |t| {
        if t == 1 {
            Box::new(Mono)
        } else {
            Box::new(SynthVoice::new(SR))
        }
    });
    assert_eq!(w, [("W0109", 4)]);
}

#[test]
fn with_voices_warns_arpeggio_but_not_off() {
    let w = voice_warnings("@arp m = 0 4 7\nA @arp m c", |_| Box::new(Mono));
    assert_eq!(w, [("W0109", 2)]);
    let w = voice_warnings("A @vib off c", |_| Box::new(Mono));
    assert!(w.is_empty());
}

#[test]
fn with_voices_warns_chords() {
    use pikopiko::{compile_with, CompileOptions};
    // 和音を書けるテスト用の音源（`basic` の同時発音数だけを変えた）
    const POLY: pikopiko::SynthSpec = pikopiko::SynthSpec {
        name: "poly",
        aliases: &[],
        polyphony: 8,
        ..pikopiko::synth::BASIC
    };
    let synths = [&pikopiko::synth::BASIC, &POLY];
    let opts = CompileOptions {
        synths: &synths,
        ..CompileOptions::default()
    };
    let (song, d) = compile_with("#synth poly\nA 'c e g'4 'd f a'4\nB c", &opts);
    let song = Arc::new(song.unwrap_or_else(|| panic!("{d:?}")));
    let (_, w) = Player::with_voices(song.clone(), SR, |_| Box::new(SynthVoice::new(SR)));
    let w: Vec<_> = w.iter().map(|d| (d.code, d.span.line)).collect();
    assert_eq!(w, [("W0110", 2)]);
    assert!(w.iter().all(|(c, _)| *c != "W0109"));
}
