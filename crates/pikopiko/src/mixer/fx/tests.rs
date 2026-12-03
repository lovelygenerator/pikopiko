//! エフェクトのチェーン（[`FxChain`]）の単体テスト。

use super::*;
use crate::mixer::param;
use crate::synth::va::VA;

/// `va` のパラメータの既定値の並び。
fn defaults() -> Vec<u32> {
    VA.params.iter().map(|p| p.default).collect()
}

fn run(chain: &mut FxChain, params: &[u32], n: usize) -> Vec<[f32; 2]> {
    let p = Params::new(params);
    (0..n)
        .map(|i| {
            let x = ((i % 37) as f32 / 18.0 - 1.0) * 0.8;
            chain.process(&p, [x, -x], 48_000.0)
        })
        .collect()
}

#[test]
fn empty_chain_passes_through() {
    let mut chain = FxChain::new();
    let out = run(&mut chain, &defaults(), 64);
    for (i, y) in out.iter().enumerate() {
        let x = ((i % 37) as f32 / 18.0 - 1.0) * 0.8;
        assert_eq!(*y, [x, -x]);
    }
}

#[test]
fn standard_chain_with_defaults_changes_nothing() {
    let mut empty = FxChain::new();
    let mut standard = FxChain::standard(48_000);
    let d = defaults();
    assert_eq!(run(&mut empty, &d, 256), run(&mut standard, &d, 256));
}

/// 世代つき（`update` を飛ばす）と世代なし（毎回 `update`）で、同じ入力に対して全サンプルが
/// 一致する。値の変更・揺れ・音の高さ・`clear` を途中で挟む。
#[test]
fn update_skip_is_bit_exact() {
    let mut slow = FxChain::standard(48_000);
    let mut fast = FxChain::standard(48_000);
    let mut vals = defaults();
    for (id, v) in [
        (param::TAPE, 60),
        (param::COMP, 50),
        (param::ROT, 70),
        (param::HARM, 50),
        (param::COMB, 40),
        (param::GRAIN, 60),
    ] {
        vals[usize::from(id)] = v;
    }
    let mut gen = 0u32;
    for i in 0..6_000usize {
        if i % 1_500 == 0 {
            // 値を書く（世代を進める）
            vals[usize::from(param::TAPE)] = (i / 1_500 * 25) as u32;
            vals[usize::from(param::ORD_GRAIN)] = (i / 1_500 % 3) as u32;
            gen += 1;
        }
        if i == 3_000 {
            slow.clear();
            fast.clear();
        }
        let hz = 220.0 + (i / 700) as f32 * 11.0;
        let m = (i / 300) as f32 * 0.5;
        let x = ((i % 37) as f32 / 18.0 - 1.0) * 0.8;
        let pa = Params::new(&vals)
            .with_grain_ctx(120.0, hz)
            .with_eq_freq_mod(m);
        let a = slow.process(&pa, [x, -x], 48_000.0);
        let pb = pa.with_gen(gen);
        let b = fast.process(&pb, [x, -x], 48_000.0);
        assert_eq!(a, b, "sample {i}");
    }
}

#[test]
fn order_matters() {
    // 歪ませてから EQ と、EQ してから歪ませるのでは音が違う（並べた順にかかっている）
    let mut d = defaults();
    d[param::CRUSH_BITS as usize] = 3;
    d[param::EQ_GAIN as usize] = 40;
    let mut a = FxChain::new().crusher().eq();
    let mut b = FxChain::new().eq().crusher();
    assert_ne!(run(&mut a, &d, 256), run(&mut b, &d, 256));
}

#[test]
fn clear_returns_to_unused_state() {
    let mut d = defaults();
    d[param::EQ_GAIN as usize] = 40;
    let mut chain = FxChain::standard(48_000);
    let first = run(&mut chain, &d, 128);
    chain.clear();
    assert_eq!(run(&mut chain, &d, 128), first);
}

#[test]
fn master_chain_keeps_quiet_sound_with_defaults() {
    // 既定値では重低音 0dB・サチュレーションなし・マルチバンドコンプなしで、音を変えない
    let mut master = FxChain::master(48_000);
    let mut empty = FxChain::new();
    let d = defaults();
    let dry = run(&mut empty, &d, 256);
    let wet = run(&mut master, &d, 256);
    assert_eq!(wet, dry);
}

#[test]
fn mbc_slots_are_off_by_default_and_work_when_asked() {
    // トラック用：既定（0）では音を変えず、強さを上げると変わる
    let d = defaults();
    let mut off = FxChain::new().mbc();
    assert_eq!(run(&mut FxChain::new(), &d, 256), run(&mut off, &d, 256));
    let mut on_params = defaults();
    on_params[param::MBC as usize] = 100;
    let mut on = FxChain::new().mbc();
    assert_ne!(
        run(&mut FxChain::new(), &on_params, 2048),
        run(&mut on, &on_params, 2048)
    );
    // マスター用は音源全体のパラメータ（`mst_mbc`）で動き、トラック用の `mbc` では動かない
    let mut master = FxChain::new().mbc_master();
    assert_eq!(
        run(&mut FxChain::new(), &on_params, 256),
        run(&mut master, &on_params, 256)
    );
    let mut master_on_params = defaults();
    master_on_params[param::MST_MBC as usize] = 100;
    let mut master = FxChain::new().mbc_master();
    assert_ne!(
        run(&mut FxChain::new(), &master_on_params, 2048),
        run(&mut master, &master_on_params, 2048)
    );
}

#[test]
fn master_chain_then_limiter_stays_under_the_ceiling() {
    // 重低音とサチュレーションで大きくしても、最後のリミッターで上限（0.95、丸めの誤差を除く）を超えない
    let mut d = defaults();
    d[param::BASS_BOOST as usize] = 24;
    d[param::SAT as usize] = 100;
    let mut master = FxChain::master(48_000);
    let mut limiter = crate::mixer::limiter::Limiter::new(48_000);
    let p = Params::new(&d);
    for i in 0..4_800 {
        let x = if i % 40 < 20 { 0.9 } else { -0.9 };
        let y = limiter.process(master.process(&p, [x, x], 48_000.0));
        assert!(y[0].abs() <= 0.951 && y[1].abs() <= 0.951, "{y:?}");
    }
}

#[test]
fn standard_order_params_follow_the_default_order() {
    // 既定値の位置では、並べた順（位置を持たない同じチェーン）と 1 サンプルも違わない
    let mut d = defaults();
    d[param::CRUSH_BITS as usize] = 4;
    d[param::EQ_GAIN as usize] = 40;
    d[param::COMP as usize] = 60;
    d[param::TDRIVE as usize] = 50;
    let mut plain = FxChain::new()
        .eq_pre()
        .drive()
        .crusher()
        .eq()
        .comp()
        .phaser()
        .flanger(48_000);
    let mut standard = FxChain::standard(48_000);
    assert_eq!(run(&mut plain, &d, 512), run(&mut standard, &d, 512));
}

#[test]
fn order_params_move_effects() {
    // EQ を歪みの前（位置 0）へ動かすと、EQ → 歪みの順で並べたチェーンと同じ音
    let mut d = defaults();
    d[param::EQ_GAIN as usize] = 44;
    d[param::TDRIVE as usize] = 80;
    let mut expect = FxChain::new().eq().drive();
    let want = run(&mut expect, &d, 512);
    let mut standard = FxChain::standard(48_000);
    assert_ne!(run(&mut standard, &d, 512), want, "既定では歪みが先");
    d[param::ORD_EQ as usize] = 0;
    let mut moved = FxChain::standard(48_000);
    assert_eq!(run(&mut moved, &d, 512), want);
}

#[test]
fn eq_pre_band_stays_just_before_drive() {
    // 歪みを最後（位置 9）へ動かしても、歪みの前のバンドは歪みの直前に付いて動く
    let mut d = defaults();
    d[param::EQ_TYPE as usize] = 5;
    d[param::EQ_FREQ as usize] = 40;
    d[param::EQ_PRE as usize] = 1;
    d[param::TDRIVE as usize] = 80;
    d[param::CRUSH_BITS as usize] = 4;
    d[param::ORD_TDRIVE as usize] = 9;
    let mut expect = FxChain::new().crusher().eq_pre().drive();
    let mut moved = FxChain::standard(48_000);
    assert_eq!(run(&mut moved, &d, 512), run(&mut expect, &d, 512));
}

#[test]
#[should_panic(expected = "MAX_FX")]
fn too_many_effects_panics_when_building() {
    let mut chain = FxChain::new();
    for _ in 0..=MAX_FX {
        chain = chain.crusher();
    }
}

/// `hz` の成分の大きさ（Goertzel、左）。
fn tone_of(y: &[[f32; 2]], hz: f32, sr: f32) -> f32 {
    let k = 2.0 * crate::mixer::m::cos(core::f32::consts::TAU * hz / sr);
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for v in y {
        let s0 = v[0] + k * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - k * s1 * s2).sqrt() / y.len() as f32
}

/// 2 倍のレートで計算すると（`sat_os`・`fold_os`・`tape_os`）、高い音を強く歪ませたときの折り返しが減る。
/// 48kHz で 9kHz のサイン波を歪ませると、5 倍音（45kHz）が 3kHz に折り返す。
#[test]
fn oversampling_reduces_aliasing() {
    let sr = 48_000.0;
    let alias = |chain: fn() -> FxChain, set: &[(usize, u32)]| {
        let mut d = defaults();
        for &(id, v) in set {
            d[id] = v;
        }
        let p = Params::new(&d);
        let mut c = chain();
        let y: Vec<[f32; 2]> = (0..9_600)
            .map(|i| {
                let x =
                    0.9 * crate::mixer::m::sin(core::f32::consts::TAU * 9_000.0 * i as f32 / sr);
                c.process(&p, [x, x], sr)
            })
            .collect();
        tone_of(&y[1_000..], 3_000.0, sr)
    };
    let sat = usize::from(param::SAT);
    let sat_os = usize::from(param::SAT_OS);
    let plain = alias(|| FxChain::new().saturate(), &[(sat, 100)]);
    let over = alias(|| FxChain::new().saturate(), &[(sat, 100), (sat_os, 1)]);
    assert!(over * 4.0 < plain, "sat：{plain} → {over}");
    let fold = usize::from(param::FOLD);
    let fold_os = usize::from(param::FOLD_OS);
    let plain = alias(|| FxChain::new().fold(), &[(fold, 60)]);
    let over = alias(|| FxChain::new().fold(), &[(fold, 60), (fold_os, 1)]);
    assert!(over * 2.0 < plain, "fold：{plain} → {over}");
    let tape = usize::from(param::TAPE);
    let tape_sat = usize::from(param::TAPE_SAT);
    let tape_tone = usize::from(param::TAPE_TONE);
    let tape_os = usize::from(param::TAPE_OS);
    // 揺れ（ワウ・フラッター）は 0 にして、飽和の折り返しだけを比べる
    let (wow, flutter) = (
        usize::from(param::TAPE_WOW),
        usize::from(param::TAPE_FLUTTER),
    );
    let set = [
        (tape, 100),
        (tape_sat, 100),
        (tape_tone, 100),
        (wow, 0),
        (flutter, 0),
    ];
    let plain = alias(|| FxChain::new().tape(48_000), &set);
    let mut with_os = set.to_vec();
    with_os.push((tape_os, 1));
    let over = alias(|| FxChain::new().tape(48_000), &with_os);
    assert!(over * 2.0 < plain, "tape：{plain} → {over}");
}
