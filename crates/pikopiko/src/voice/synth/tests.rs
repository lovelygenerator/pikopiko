//! 声の合成の単体テスト（子音の形と区間の長さの突き合わせ、歌った音の性質）。

use super::*;
use crate::voice::Nasal;

const ALL: [Consonant; 24] = [
    Consonant::None,
    Consonant::K,
    Consonant::G,
    Consonant::T,
    Consonant::R,
    Consonant::N,
    Consonant::M,
    Consonant::S,
    Consonant::H,
    Consonant::Y,
    Consonant::W,
    Consonant::D,
    Consonant::Z,
    Consonant::B,
    Consonant::P,
    Consonant::Sh,
    Consonant::Ch,
    Consonant::J,
    Consonant::Ts,
    Consonant::F,
    Consonant::MoraicNasal(Nasal::M),
    Consonant::MoraicNasal(Nasal::N),
    Consonant::MoraicNasal(Nasal::Ng),
    Consonant::MoraicNasal(Nasal::Nasalized),
];

fn is_vowel(s: &ConsState) -> bool {
    s.shape.is_none() && s.noise == 0.0 && s.voice == 1.0 && !s.nasalized
}

#[test]
fn consonant_lengths_match_the_states() {
    for c in ALL {
        let len = cons_len_ms(c);
        if len.is_infinite() {
            assert!(!is_vowel(&cons_state(c, 10.0)), "{c:?}");
            continue;
        }
        assert!(
            is_vowel(&cons_state(c, (len + 0.01) / 1000.0)),
            "{c:?} の後"
        );
        if len > 0.0 {
            assert!(
                !is_vowel(&cons_state(c, (len - 0.5) / 1000.0)),
                "{c:?} の終わり"
            );
        }
    }
}

#[test]
fn closures_are_silent_and_skipping_them_reaches_the_burst() {
    for c in ALL {
        let skip = closure_secs(c);
        if skip == 0.0 {
            continue;
        }
        // 閉鎖の間はノイズがなく、飛ばした所からは破裂か摩擦のノイズが出る
        assert_eq!(cons_state(c, skip * 0.5).noise, 0.0, "{c:?}");
        assert!(cons_state(c, skip + 0.002).noise > 0.0, "{c:?}");
    }
}

#[test]
fn sokuon_closure_is_short() {
    assert!((sokuon_closure_at(0.5) - 0.42).abs() < 1e-6);
    assert!((sokuon_closure_at(0.1) - 0.06).abs() < 1e-6);
    assert!(sokuon_closure_at(f32::INFINITY).is_infinite());
}
