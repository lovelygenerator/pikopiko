//! 効果音の割り込み（`Interrupt`）の影の状態と、返すときの書き戻し。

use pikopiko_runtime::interrupt::{Interrupt, SfxChannels, SfxError};
use pikopiko_runtime::Synth;

#[derive(Debug, Clone, PartialEq)]
enum Call {
    Reset,
    Tone(usize, u8),
    Param(usize, u8, u32),
    On(usize, u8, u8),
    Off(usize),
    Vol(usize, u8),
    Pitch(usize, i32),
    Chord(usize, Vec<u8>, u8),
}

/// 呼ばれた順に記録する音源（3 チャンネル）。
#[derive(Default)]
struct Log(Vec<Call>);

impl Synth for Log {
    fn channels(&self) -> usize {
        3
    }
    fn reset(&mut self) {
        self.0.push(Call::Reset);
    }
    fn set_tone(&mut self, ch: usize, tone: u8) {
        self.0.push(Call::Tone(ch, tone));
    }
    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        self.0.push(Call::Param(ch, param, value));
    }
    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        self.0.push(Call::On(ch, key, vel));
    }
    fn note_off(&mut self, ch: usize) {
        self.0.push(Call::Off(ch));
    }
    fn set_volume(&mut self, ch: usize, vel: u8) {
        self.0.push(Call::Vol(ch, vel));
    }
    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        self.0.push(Call::Pitch(ch, cents_q8));
    }
    fn next(&mut self, _audible: u32) -> [f32; 2] {
        [0.0; 2]
    }
    fn chord_on(&mut self, ch: usize, keys: &[u8], vel: u8, _legato: bool) {
        self.0.push(Call::Chord(ch, keys.to_vec(), vel));
    }
}

/// AY に似た設定：パラメータ 0 = トラック単位（既定 0）、1 = 音源全体（既定 9）。
fn ints() -> Interrupt<3, 8> {
    let mut i = Interrupt::new();
    i.set_param_info(0, 0, false);
    i.set_param_info(1, 9, true);
    i.set_default_tone(0);
    i
}

#[test]
fn channels_resolve() {
    assert_eq!(SfxChannels::AUTO.resolve(1, 3).unwrap()[..1], [2]);
    assert_eq!(SfxChannels::AUTO.resolve(2, 3).unwrap()[..2], [2, 1]);
    assert_eq!(SfxChannels::new(&[0]).resolve(1, 3).unwrap()[..1], [0]);
    assert!(SfxChannels::new(&[3]).resolve(1, 3).is_none());
    assert!(SfxChannels::new(&[1, 1]).resolve(2, 3).is_none());
    assert!(SfxChannels::AUTO.resolve(4, 3).is_none());
    assert!(SfxChannels::AUTO.resolve(0, 3).is_none());
}

#[test]
fn borrowed_channel_writes_go_to_the_shadow_and_come_back() {
    let mut synth = Log::default();
    let mut i = ints();
    {
        let mut b = i.bgm(&mut synth);
        b.set_tone(2, 1);
        b.set_param(2, 0, 5);
        b.note_on(2, 60, 12);
    }
    synth.0.clear();
    i.start(&mut synth, 0, 1, SfxChannels::AUTO, 10, 3).unwrap();
    // 鳴らし始め：音を止め、ずれを 0、効果音の音色、トラック単位のパラメータは既定値
    assert_eq!(
        synth.0,
        [
            Call::Off(2),
            Call::Pitch(2, 0),
            Call::Tone(2, 3),
            Call::Param(2, 0, 0)
        ]
    );
    assert_eq!(i.borrowed(), 0b100);
    assert_eq!(i.audible(0b001), 0b101);
    synth.0.clear();
    // BGM の書き込みは影の状態にだけ入る（借りていないチャンネルにはそのまま）
    {
        let mut b = i.bgm(&mut synth);
        b.note_on(2, 64, 10);
        b.set_volume(2, 8);
        b.set_pitch(2, 256);
        b.note_on(0, 48, 15);
    }
    assert_eq!(synth.0, [Call::On(0, 48, 15)]);
    synth.0.clear();
    // 効果音はトラック 0 = チャンネル 2 に書く
    {
        let mut s = i.sfx(&mut synth, 0);
        assert_eq!(s.channels(), 1);
        s.note_on(0, 80, 15);
        s.note_on(1, 80, 15); // 割り当てのないトラックは無視
    }
    assert_eq!(synth.0, [Call::On(2, 80, 15)]);
    synth.0.clear();
    // 返す：止めて、BGM の音色・パラメータ・ずれを書き戻し、鳴っていた音をその場で鳴らし直す
    i.stop(&mut synth, 0);
    assert_eq!(
        synth.0,
        [
            Call::Off(2),
            Call::Tone(2, 1),
            Call::Param(2, 0, 5),
            Call::Pitch(2, 256),
            Call::On(2, 64, 8),
        ]
    );
    assert_eq!(i.borrowed(), 0);
    // 返した後は BGM がそのまま書く
    synth.0.clear();
    i.bgm(&mut synth).note_off(2);
    assert_eq!(synth.0, [Call::Off(2)]);
}

#[test]
fn synth_wide_params_are_held_and_restored() {
    let mut synth = Log::default();
    let mut i = ints();
    i.bgm(&mut synth).set_param(0, 1, 4);
    i.start(&mut synth, 0, 1, SfxChannels::AUTO, 0, 0).unwrap();
    i.sfx(&mut synth, 0).set_param(0, 1, 7);
    synth.0.clear();
    // 効果音が書いた音源全体のパラメータは、BGM が書いても効果音の間は音源へ送らない
    i.bgm(&mut synth).set_param(0, 1, 5);
    assert!(synth.0.is_empty());
    i.stop(&mut synth, 0);
    // 返すときに BGM の最後の値へ戻す
    assert!(synth.0.contains(&Call::Param(0, 1, 5)), "{:?}", synth.0);
    // 効果音が書かなかった音源全体のパラメータは、効果音の間も BGM が書く
    i.start(&mut synth, 0, 1, SfxChannels::AUTO, 0, 0).unwrap();
    synth.0.clear();
    i.bgm(&mut synth).set_param(0, 1, 6);
    assert_eq!(synth.0, [Call::Param(0, 1, 6)]);
}

#[test]
fn untouched_bgm_channel_goes_back_to_defaults() {
    let mut synth = Log::default();
    let mut i = ints();
    i.start(&mut synth, 1, 1, SfxChannels::new(&[1]), 0, 2)
        .unwrap();
    {
        let mut s = i.sfx(&mut synth, 1);
        s.set_param(0, 0, 3);
        s.note_on(0, 70, 15);
    }
    synth.0.clear();
    i.stop(&mut synth, 1);
    assert_eq!(
        synth.0,
        [
            Call::Off(1),
            Call::Tone(1, 0),
            Call::Param(1, 0, 0),
            Call::Pitch(1, 0)
        ]
    );
}

#[test]
fn priority_and_replacing() {
    let mut synth = Log::default();
    let mut i = ints();
    i.start(&mut synth, 0, 1, SfxChannels::AUTO, 10, 0).unwrap();
    // 低い優先度は鳴らせない
    assert_eq!(
        i.start(&mut synth, 1, 1, SfxChannels::AUTO, 9, 0),
        Err(SfxError::Busy)
    );
    assert!(i.is_active(0) && !i.is_active(1));
    // 同じか高ければ取り替える（止めた枠をビットで返す）
    assert_eq!(
        i.start(&mut synth, 1, 1, SfxChannels::AUTO, 10, 0),
        Ok(0b01)
    );
    assert!(!i.is_active(0) && i.is_active(1));
    // 別のチャンネルなら並んで鳴る
    assert_eq!(
        i.start(&mut synth, 2, 1, SfxChannels::new(&[0]), 0, 0),
        Ok(0)
    );
    assert_eq!(i.borrowed(), 0b101);
    // 範囲外
    assert_eq!(
        i.start(&mut synth, 4, 1, SfxChannels::AUTO, 0, 0),
        Err(SfxError::BadSlot)
    );
    assert_eq!(
        i.start(&mut synth, 3, 1, SfxChannels::new(&[5]), 0, 0),
        Err(SfxError::BadChannels)
    );
    i.stop_all(&mut synth);
    assert_eq!(i.borrowed(), 0);
    assert!(!i.any_active());
}

#[test]
fn chords_are_restored() {
    let mut synth = Log::default();
    let mut i = ints();
    i.bgm(&mut synth).chord_on(2, &[60, 64, 67], 11, false);
    i.start(&mut synth, 0, 1, SfxChannels::AUTO, 0, 0).unwrap();
    synth.0.clear();
    i.stop(&mut synth, 0);
    assert_eq!(synth.0.last(), Some(&Call::Chord(2, vec![60, 64, 67], 11)));
}

#[test]
fn bgm_reset_without_sfx_clears_everything() {
    let mut synth = Log::default();
    let mut i = ints();
    i.start(&mut synth, 0, 1, SfxChannels::AUTO, 0, 0).unwrap();
    i.stop(&mut synth, 0);
    i.bgm(&mut synth).reset();
    assert_eq!(i.borrowed(), 0);
    assert_eq!(synth.0.last(), Some(&Call::Reset));
}

#[test]
fn bgm_reset_keeps_a_playing_sfx() {
    // BGM のループ・シーク・マーカーへの移動で戻っても、鳴っている効果音は止めない
    let mut synth = Log::default();
    let mut i = ints();
    i.start(&mut synth, 0, 1, SfxChannels::AUTO, 0, 0).unwrap();
    synth.0.clear();
    i.bgm(&mut synth).reset();
    assert!(i.is_active(0));
    assert_eq!(i.borrowed(), 1 << 2);
    assert!(!synth.0.contains(&Call::Reset));
    // 借りていない A・B は音を止める
    assert!(synth.0.contains(&Call::Off(0)) && synth.0.contains(&Call::Off(1)));
    assert!(!synth.0.contains(&Call::Off(2)));
}

/// パラメータを覚えて読める音源（3 チャンネル、パラメータ 0 = パン。初めの値は A=0, B=8, C=16）。
struct Pans {
    pans: [u32; 3],
    log: Vec<Call>,
}

impl Synth for Pans {
    fn channels(&self) -> usize {
        3
    }
    fn reset(&mut self) {}
    fn set_tone(&mut self, _: usize, _: u8) {}
    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        if param == 0 {
            self.pans[ch] = value;
        }
        self.log.push(Call::Param(ch, param, value));
    }
    fn note_on(&mut self, _: usize, _: u8, _: u8) {}
    fn note_off(&mut self, _: usize) {}
    fn set_volume(&mut self, _: usize, _: u8) {}
    fn set_pitch(&mut self, _: usize, _: i32) {}
    fn next(&mut self, _audible: u32) -> [f32; 2] {
        [0.0; 2]
    }
    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        (param == 0).then(|| self.pans[ch])
    }
}

fn pans() -> (Pans, Interrupt<3, 8>) {
    let mut i = Interrupt::new();
    i.set_param_info(0, 8, false); // 既定値は中央
    (
        Pans {
            pans: [0, 8, 16],
            log: Vec::new(),
        },
        i,
    )
}

#[test]
fn sfx_only_param_goes_back_to_the_value_before_the_sfx() {
    let (mut synth, mut i) = pans();
    i.start(&mut synth, 0, 1, SfxChannels::AUTO, 0, 0).unwrap();
    i.sfx(&mut synth, 0).set_param(0, 0, 3);
    assert_eq!(synth.pans[2], 3);
    i.stop(&mut synth, 0);
    // 既定値（8）ではなく、効果音の前の値（オプションで決まった 16）に戻る
    assert_eq!(synth.pans, [0, 8, 16]);
}

#[test]
fn bgm_param_returns_to_its_initial_value_for_the_sfx_and_back_after() {
    let (mut synth, mut i) = pans();
    i.bgm(&mut synth).set_param(2, 0, 12);
    i.start(&mut synth, 0, 1, SfxChannels::AUTO, 0, 0).unwrap();
    // 効果音は BGM の値を引き継がず、初めの値（16）から鳴る
    assert_eq!(synth.pans[2], 16);
    // 借りている間に BGM が書いた値は、返すときに効く
    i.bgm(&mut synth).set_param(2, 0, 10);
    assert_eq!(synth.pans[2], 16);
    i.stop(&mut synth, 0);
    assert_eq!(synth.pans[2], 10);
}

#[test]
fn restarting_the_same_sfx_keeps_the_value_before_the_first_one() {
    let (mut synth, mut i) = pans();
    i.start(&mut synth, 0, 1, SfxChannels::AUTO, 0, 0).unwrap();
    i.sfx(&mut synth, 0).set_param(0, 0, 3);
    // 鳴っている間に頭から鳴らし直しても、効果音の値（3）を「前の値」として覚えない
    i.start(&mut synth, 0, 1, SfxChannels::AUTO, 0, 0).unwrap();
    i.sfx(&mut synth, 0).set_param(0, 0, 4);
    // 別の効果音に取り替えても同じ
    i.start(&mut synth, 1, 1, SfxChannels::AUTO, 0, 0).unwrap();
    i.sfx(&mut synth, 1).set_param(0, 0, 5);
    i.stop(&mut synth, 1);
    assert_eq!(synth.pans[2], 16);
}

#[test]
fn bgm_rewind_returns_to_the_initial_value() {
    let (mut synth, mut i) = pans();
    i.bgm(&mut synth).set_param(0, 0, 6);
    i.start(&mut synth, 0, 1, SfxChannels::AUTO, 0, 0).unwrap();
    i.reset_bgm(&mut synth);
    assert_eq!(synth.pans[0], 0);
}

/// エラーの文は `locales/errors-*.ftl` の表から出る（`Display` は既定の言語＝英語、ほかの言語は `InLang`）。
#[test]
fn error_texts_come_from_the_tables() {
    use pikopiko_runtime::binary::DecodeError;
    use pikopiko_runtime::interrupt::SfxError;
    use pikopiko_runtime::text::{InLang, DEFAULT_LANG};
    assert_eq!(DEFAULT_LANG, "en");
    assert_eq!(
        DecodeError::BadOp { track: 1, at: 2 }.to_string(),
        "Invalid instruction at byte 2 of track 1"
    );
    assert_eq!(
        InLang(&DecodeError::BadOp { track: 1, at: 2 }, "ja").to_string(),
        "トラック 1 の 2 バイト目の命令が不正"
    );
    assert_eq!(
        InLang(&DecodeError::Version(9), "en").to_string(),
        "Unsupported format version 9"
    );
    assert_eq!(
        SfxError::Busy.to_string(),
        "A higher-priority sound effect is using the channel"
    );
    assert_eq!(
        InLang(&SfxError::Busy, "ja").to_string(),
        "優先度の高い効果音がチャンネルを使っている"
    );
    // 表にない言語は基準の英語
    assert_eq!(
        InLang(&SfxError::BadSlot, "fr").to_string(),
        "The sound-effect slot number is out of range"
    );
}
