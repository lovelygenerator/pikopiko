//! パラメータ番号の 2 ページ（0〜255 と 256〜511）の振り分け。
//! 1 バイトの `Synth::set_param` を変えずに 256 個を超える番号を扱うための約束を見張る。

use pikopiko_runtime::{param_id, set_param_id, Synth, PARAM_PAGE};

/// どの口が呼ばれたかを覚える音源。
#[derive(Default)]
struct Pages {
    lo: Vec<(usize, u8, u32)>,
    hi: Vec<(usize, u8, u32)>,
}

impl Synth for Pages {
    fn channels(&self) -> usize {
        1
    }
    fn reset(&mut self) {}
    fn set_tone(&mut self, _: usize, _: u8) {}
    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        self.lo.push((ch, param, value));
    }
    fn set_param_hi(&mut self, ch: usize, param: u8, value: u32) {
        self.hi.push((ch, param, value));
    }
    fn param(&self, _: usize, param: u8) -> Option<u32> {
        Some(u32::from(param))
    }
    fn param_hi(&self, _: usize, param: u8) -> Option<u32> {
        Some(1000 + u32::from(param))
    }
    fn note_on(&mut self, _: usize, _: u8, _: u8) {}
    fn note_off(&mut self, _: usize) {}
    fn set_volume(&mut self, _: usize, _: u8) {}
    fn set_pitch(&mut self, _: usize, _: i32) {}
    fn next(&mut self, _: u32) -> [f32; 2] {
        [0.0; 2]
    }
}

/// 内蔵音源のように 1 ページ目しか知らない音源（高いほうの口は既定のまま）。
struct Legacy(Vec<u8>);

impl Synth for Legacy {
    fn channels(&self) -> usize {
        1
    }
    fn reset(&mut self) {}
    fn set_tone(&mut self, _: usize, _: u8) {}
    fn set_param(&mut self, _: usize, param: u8, _: u32) {
        self.0.push(param);
    }
    fn note_on(&mut self, _: usize, _: u8, _: u8) {}
    fn note_off(&mut self, _: usize) {}
    fn set_volume(&mut self, _: usize, _: u8) {}
    fn set_pitch(&mut self, _: usize, _: i32) {}
    fn next(&mut self, _: u32) -> [f32; 2] {
        [0.0; 2]
    }
}

#[test]
fn ids_below_256_use_the_original_port() {
    let mut s = Pages::default();
    set_param_id(&mut s, 0, 0, 1);
    set_param_id(&mut s, 0, 255, 2);
    assert_eq!(s.lo, [(0, 0, 1), (0, 255, 2)]);
    assert!(s.hi.is_empty());
    assert_eq!(param_id(&s, 0, 255), Some(255));
}

#[test]
fn ids_from_256_use_the_high_port_minus_the_page() {
    let mut s = Pages::default();
    set_param_id(&mut s, 0, PARAM_PAGE, 7);
    set_param_id(&mut s, 0, 511, 8);
    assert_eq!(s.hi, [(0, 0, 7), (0, 255, 8)]);
    assert!(s.lo.is_empty());
    assert_eq!(param_id(&s, 0, 300), Some(1044));
}

#[test]
fn legacy_synths_ignore_the_high_page() {
    let mut s = Legacy(Vec::new());
    set_param_id(&mut s, 0, 3, 1);
    set_param_id(&mut s, 0, 300, 1);
    assert_eq!(s.0, [3]);
    assert_eq!(param_id(&s, 0, 300), None);
}

/// 値の並びから効果音のパラメータを作る（範囲に丸める、数が違えば `None`）。
#[cfg(feature = "sfx")]
#[test]
fn sfx_params_from_values() {
    use pikopiko_runtime::synth::sfx::{id, Category, SfxParams, PARAMS};
    let p = Category::Laser.preset();
    assert_eq!(SfxParams::from_values(p.values()), Some(p));
    assert_eq!(SfxParams::from_values(&[0; 3]), None);
    let big = [u16::MAX; id::COUNT];
    let q = SfxParams::from_values(&big).unwrap();
    for (i, def) in PARAMS.iter().enumerate() {
        assert_eq!(q.get(i), def.max);
    }
}
