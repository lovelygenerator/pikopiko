//! このクレートの誤りの型が、全部の種類に英語と日本語の文を持つことを確かめるテスト。
//!
//! 何のためにあるか：誤りの文は `Localized::text_key` の `match` で決め、キーがどの言語の表にもあることは
//! `pikopiko-textgen` のビルドが確かめる。しかし種類を足したとき、その種類の文が値を埋めきれているか
//! （`{ $名前 }` が残らないか）・英語に日本語が混ざらないか・日本語の表にちゃんと訳があるかは誰も見ていなかった。
//! ここで全部の種類の見本を作って両方の言語で出す。
//!
//! 見本の一覧は、同じクレートの中の網羅した `match`（`witness`）で守る：種類を足すと `witness` が
//! コンパイルで止まり、見本に足すことを思い出させる（型は `#[non_exhaustive]` だが、同じクレートの中では網羅できる）。
//! 本体（`pikopiko`）にも同じテストがある。

extern crate std;

use crate::text::{InLang, Localized};
use std::string::ToString;

/// 日本語の文字（ひらがな・カタカナ・漢字）を含むか。
fn has_japanese(s: &str) -> bool {
    s.chars()
        .any(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}'))
}

/// 英語の文は値が埋まり（`{` が残らない）キーのままでなく日本語が混ざらない。日本語の文は訳がある。
/// `Display` は英語の文と同じ。
pub(crate) fn assert_texts<E: Localized + core::fmt::Display + core::fmt::Debug>(samples: &[E]) {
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

#[test]
fn decode_errors_have_texts() {
    use crate::binary::DecodeError;
    fn witness(e: &DecodeError) {
        match e {
            DecodeError::Truncated
            | DecodeError::Version(_)
            | DecodeError::Tracks(_)
            | DecodeError::Header
            | DecodeError::BadOp { .. }
            | DecodeError::BadRef { .. }
            | DecodeError::BadLoop { .. }
            | DecodeError::TooComplex => {}
        }
    }
    let v = [
        DecodeError::Truncated,
        DecodeError::Version(9),
        DecodeError::Tracks(0),
        DecodeError::Header,
        DecodeError::BadOp { track: 1, at: 2 },
        DecodeError::BadRef { track: 1, at: 2 },
        DecodeError::BadLoop { track: 1 },
        DecodeError::TooComplex,
    ];
    v.iter().for_each(witness);
    assert_texts(&v);
}

#[test]
fn sfx_channel_errors_have_texts() {
    use crate::interrupt::SfxError;
    fn witness(e: &SfxError) {
        match e {
            SfxError::BadSlot | SfxError::BadChannels | SfxError::Busy => {}
        }
    }
    let v = [SfxError::BadSlot, SfxError::BadChannels, SfxError::Busy];
    v.iter().for_each(witness);
    assert_texts(&v);
}

#[cfg(feature = "sfx")]
#[test]
fn sfx_parse_errors_have_texts() {
    use crate::synth::sfx::ParseError;
    fn witness(e: &ParseError<'_>) {
        match e {
            ParseError::BadTone(_)
            | ParseError::UnknownParam(_)
            | ParseError::BadValue(_)
            | ParseError::OutOfRange(_)
            | ParseError::BadToken(_) => {}
        }
    }
    let v = [
        ParseError::BadTone("x"),
        ParseError::UnknownParam("x"),
        ParseError::BadValue("x"),
        ParseError::OutOfRange("x"),
        ParseError::BadToken("x"),
    ];
    v.iter().for_each(witness);
    assert_texts(&v);
}

#[test]
fn rack_errors_have_texts() {
    use crate::rack::RackError;
    fn witness(e: &RackError) {
        match e {
            RackError::TooManySynths
            | RackError::TooManyTracks
            | RackError::NoSuchSynth(_)
            | RackError::NoFreeChannel(_) => {}
        }
    }
    let v = [
        RackError::TooManySynths,
        RackError::TooManyTracks,
        RackError::NoSuchSynth(5),
        RackError::NoFreeChannel(1),
    ];
    v.iter().for_each(witness);
    assert_texts(&v);
}
