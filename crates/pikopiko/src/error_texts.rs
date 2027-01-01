//! このクレートの誤りの型が、全部の種類に英語と日本語の文を持つことを確かめるテスト。
//!
//! 何のためにあるか・形は `pikopiko-runtime` の同じ名前のモジュールと同じ：全部の種類の見本を作って
//! 両方の言語で出し、値が埋まっていること・英語に日本語が混ざらないこと・日本語の訳があることを見る。
//! 見本の一覧は網羅した `match`（`witness`）で守るので、種類を足すとコンパイルで止まる。
//! キーが表にあること自体は `tests/integration/localization.rs` とビルドが確かめる。

use crate::text::{InLang, Localized};

/// 日本語の文字（ひらがな・カタカナ・漢字）を含むか。
fn has_japanese(s: &str) -> bool {
    s.chars()
        .any(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}'))
}

/// 英語の文は値が埋まり（`{` が残らない）キーのままでなく日本語が混ざらない。日本語の文は訳がある。
/// `Display` は英語の文と同じ。
fn assert_texts<E: Localized + core::fmt::Display + core::fmt::Debug>(samples: &[E]) {
    for e in samples {
        let en = InLang(e, "en").to_string();
        let ja = InLang(e, "ja").to_string();
        assert!(
            !en.contains('{') && !en.starts_with("err-") && !has_japanese(&en),
            "{e:?}: {en}"
        );
        assert!(!ja.contains('{') && has_japanese(&ja), "{e:?}: {ja}");
        assert_eq!(e.to_string(), en, "{e:?}");
    }
}

fn encode_samples() -> Vec<crate::export::binary::EncodeError> {
    use crate::export::binary::EncodeError as E;
    fn witness(e: &E) {
        match e {
            E::NoTracks
            | E::TooManyTracks(_)
            | E::TooLong
            | E::TooManyEnvelopes(_)
            | E::TooManyVibratos(_)
            | E::TooManyDetunes(_)
            | E::TooManyArps(_)
            | E::TooManyMarkers(_)
            | E::TooManyWaves(_)
            | E::Chord
            | E::Shot
            | E::TooManyDuties(_)
            | E::TooManyFmPatches(_)
            | E::SynthName(_)
            | E::PcmBankTooLarge(_)
            | E::SynthBus => {}
        }
    }
    let v = vec![
        E::NoTracks,
        E::TooManyTracks(30),
        E::TooLong,
        E::TooManyEnvelopes(300),
        E::TooManyVibratos(300),
        E::TooManyDetunes(300),
        E::TooManyArps(300),
        E::TooManyMarkers(300),
        E::TooManyWaves(300),
        E::Chord,
        E::Shot,
        E::TooManyDuties(300),
        E::TooManyFmPatches(300),
        E::SynthName("x".into()),
        E::PcmBankTooLarge(2_000_000),
        E::SynthBus,
    ];
    v.iter().for_each(witness);
    v
}

#[test]
fn encode_errors_have_texts() {
    assert_texts(&encode_samples());
}

#[test]
fn player_sfx_errors_have_texts() {
    use crate::SfxError as E;
    fn witness(e: &E) {
        match e {
            E::SynthMismatch
            | E::Encode
            | E::BadTracks
            | E::Full
            | E::Unknown
            | E::BadChannels
            | E::Busy => {}
        }
    }
    let v = [
        E::SynthMismatch,
        E::Encode,
        E::BadTracks,
        E::Full,
        E::Unknown,
        E::BadChannels,
        E::Busy,
    ];
    v.iter().for_each(witness);
    assert_texts(&v);
}

#[cfg(feature = "vgm")]
#[test]
fn vgm_errors_have_texts() {
    use crate::export::vgm::VgmError as E;
    fn witness(e: &E) {
        match e {
            E::UnsupportedSynth(_) | E::Encode(_) | E::TooLong => {}
        }
    }
    let mut v = vec![E::UnsupportedSynth("x".into()), E::TooLong];
    v.extend(encode_samples().into_iter().map(E::Encode));
    v.iter().for_each(witness);
    assert_texts(&v);
}

#[cfg(feature = "mixer")]
#[test]
fn mixer_errors_have_texts() {
    use crate::mixer::MixerError as E;
    fn witness(e: &E) {
        match e {
            E::QueueFull
            | E::TooManySounds
            | E::NotPlaying
            | E::SampleRateMismatch
            | E::NoSuchBus
            | E::NotLookahead
            | E::NoSuchOut => {}
        }
    }
    let v = [
        E::QueueFull,
        E::TooManySounds,
        E::NotPlaying,
        E::SampleRateMismatch,
        E::NoSuchBus,
        E::NotLookahead,
        E::NoSuchOut,
    ];
    v.iter().for_each(witness);
    assert_texts(&v);
}

/// 出力の誤り。cpal の誤りは種類ごとに文が決まる（決まった文のない種類は cpal の文を添える）。
#[cfg(feature = "output")]
#[test]
fn output_errors_have_texts() {
    use crate::output::OutputError as E;
    use cpal::ErrorKind as K;
    fn witness(e: &E) {
        match e {
            E::NoDevice | E::DeviceNotFound(_) | E::UnsupportedFormat(_) | E::Backend(_) => {}
        }
    }
    let mut v = vec![
        E::NoDevice,
        E::DeviceNotFound("USB".into()),
        E::UnsupportedFormat(cpal::SampleFormat::U8),
    ];
    for k in [
        K::DeviceBusy,
        K::DeviceChanged,
        K::DeviceNotAvailable,
        K::HostUnavailable,
        K::InvalidInput,
        K::PermissionDenied,
        K::RealtimeDenied,
        K::ResourceExhausted,
        K::StreamInvalidated,
        K::UnsupportedConfig,
        K::UnsupportedOperation,
        K::Xrun,
        K::BackendError,
        K::Other,
    ] {
        v.push(E::Backend(cpal::Error::new(k)));
    }
    v.iter().for_each(witness);
    assert_texts(&v);
}

#[cfg(feature = "va")]
#[test]
fn va_errors_have_texts() {
    use crate::synth::va::{dx7::Dx7Error, SampleError as S};
    fn witness(e: &S) {
        match e {
            S::NotWav
            | S::Unsupported { .. }
            | S::NoChannels
            | S::Empty
            | S::TooLong
            | S::BadRate
            | S::NotDrum(_)
            | S::BadSlot(_) => {}
        }
    }
    let v = [
        S::NotWav,
        S::Unsupported { format: 2, bits: 4 },
        S::NoChannels,
        S::Empty,
        S::TooLong,
        S::BadRate,
        S::NotDrum(9),
        S::BadSlot(99),
    ];
    v.iter().for_each(witness);
    assert_texts(&v);
    fn witness_dx7(e: &Dx7Error) {
        match e {
            Dx7Error::Unrecognized | Dx7Error::BadValue { .. } => {}
        }
    }
    let d = [Dx7Error::Unrecognized, Dx7Error::BadValue { voice: 3 }];
    d.iter().for_each(witness_dx7);
    assert_texts(&d);
}

#[cfg(feature = "sfx-hd")]
#[test]
fn sfx_hd_parse_errors_have_texts() {
    use crate::synth::sfx_hd::ParseError as E;
    fn witness(e: &E<'_>) {
        match e {
            E::BadTone(_)
            | E::UnknownParam(_)
            | E::BadValue(_)
            | E::OutOfRange(_)
            | E::BadToken(_) => {}
        }
    }
    let v = [
        E::BadTone("x"),
        E::UnknownParam("x"),
        E::BadValue("x"),
        E::OutOfRange("x"),
        E::BadToken("x"),
    ];
    v.iter().for_each(witness);
    assert_texts(&v);
}

#[test]
fn derive_errors_have_texts() {
    use crate::synth::derived::DeriveError as E;
    fn witness(e: &E) {
        match e {
            E::BadName(_)
            | E::NameTaken(_)
            | E::UnknownBase(_)
            | E::BadChannels { .. }
            | E::UnknownTone(_)
            | E::UnknownParam(_)
            | E::BadParamRange(_)
            | E::TooLate => {}
        }
    }
    let v = [
        E::BadName("x".into()),
        E::NameTaken("x".into()),
        E::UnknownBase("x".into()),
        E::BadChannels { value: 9, max: 3 },
        E::UnknownTone(9),
        E::UnknownParam("x".into()),
        E::BadParamRange("x".into()),
        E::TooLate,
    ];
    v.iter().for_each(witness);
    assert_texts(&v);
}

#[cfg(feature = "voice")]
#[test]
fn voice_errors_have_texts() {
    use crate::voice::VoiceError as E;
    fn witness(e: &E) {
        match e {
            E::OutOfRange(_)
            | E::UnknownKey(_)
            | E::BadValue(_)
            | E::BadSyllable(_)
            | E::Empty
            | E::SampleRate(_) => {}
        }
    }
    let v = [
        E::OutOfRange("x"),
        E::UnknownKey("x".into()),
        E::BadValue("x".into()),
        E::BadSyllable("x".into()),
        E::Empty,
        E::SampleRate(4000),
    ];
    v.iter().for_each(witness);
    assert_texts(&v);
}

#[cfg(feature = "vocoder")]
#[test]
fn vocoder_errors_have_texts() {
    use crate::vocoder::VocoderError as E;
    fn witness(e: &E) {
        match e {
            E::OutOfRange(_) => {}
        }
    }
    let v = [E::OutOfRange("x")];
    v.iter().for_each(witness);
    assert_texts(&v);
}

#[test]
fn note_edit_errors_have_texts() {
    use crate::composer::edit::NoteEditError as E;
    fn witness(e: &E) {
        match e {
            E::Invalid(_)
            | E::NotFound
            | E::InLoop
            | E::InMacro
            | E::Included
            | E::Grouped
            | E::Tied
            | E::NoRest
            | E::BadLength
            | E::OutOfRange
            | E::Unresolved => {}
        }
    }
    let v = vec![
        E::Invalid(Vec::new()),
        E::NotFound,
        E::InLoop,
        E::InMacro,
        E::Included,
        E::Grouped,
        E::Tied,
        E::NoRest,
        E::BadLength,
        E::OutOfRange,
        E::Unresolved,
    ];
    v.iter().for_each(witness);
    assert_texts(&v);
}
