//! DX7 のパッチの取り込み（`pikopiko::synth::va::dx7`）と、`@15` の DX7 のアルゴリズムの表（`fmx_algo` 32〜63）。
#![cfg(feature = "va")]

use pikopiko::synth::va::dx7::{self, Dx7Error};

/// 詰めた 1 ボイスを作る（OP6 のブロックから並ぶ）。
fn packed_voice(algo: u8, fb: u8, name: &[u8; 10]) -> [u8; 128] {
    let mut b = [0u8; 128];
    for i in 0..6 {
        let o = &mut b[i * 17..i * 17 + 17];
        o[0..4].copy_from_slice(&[99, 60, 50, 40]); // R1〜R4
        o[4..8].copy_from_slice(&[99, 99, 99, 0]); // L1〜L4
        o[12] = 7 << 3; // ずれなし
        o[14] = 90; // 出力レベル
        o[15] = 1 << 1; // 比率、粗調整 1
        o[16] = 0;
    }
    // OP1（最後のブロック）は出力 99、OP2（最後から 2 つ目）は粗調整 2
    b[5 * 17 + 14] = 99;
    b[4 * 17 + 15] = 2 << 1;
    b[110] = algo;
    b[111] = fb;
    b[117] = 24;
    b[118..128].copy_from_slice(name);
    b
}

#[test]
fn reads_a_packed_voice_in_op1_first_order() {
    let v = &dx7::parse_sysex(&packed_voice(4, 6, b"E.PIANO 1 ")).unwrap()[0];
    assert_eq!(v.name, "E.PIANO 1");
    assert_eq!((v.algorithm, v.feedback, v.transpose), (4, 6, 24));
    assert_eq!(v.ops[0].output_level, 99); // OP1
    assert_eq!(v.ops[1].coarse, 2); // OP2
    assert_eq!(v.ops[0].coarse, 1);
}

#[test]
fn reads_sysex_bank_and_single_dump() {
    let mut bank = vec![0xF0, 0x43, 0x00, 0x09, 0x20, 0x00];
    for i in 0..32u8 {
        bank.extend_from_slice(&packed_voice(i, 0, b"VOICE     "));
    }
    bank.extend_from_slice(&[0, 0xF7]);
    assert_eq!(bank.len(), 4104);
    let voices = dx7::parse_sysex(&bank).unwrap();
    assert_eq!(voices.len(), 32);
    assert_eq!(voices[31].algorithm, 31);
    // 4096 バイトの中身だけでも読める
    assert_eq!(dx7::parse_sysex(&bank[6..6 + 4096]).unwrap().len(), 32);

    // 詰めていない 1 ボイス（OP6 から 21 バイトずつ）
    let mut single = [0u8; 155];
    for i in 0..6 {
        let o = &mut single[i * 21..i * 21 + 21];
        o[0..4].copy_from_slice(&[99, 50, 50, 50]);
        o[4..8].copy_from_slice(&[99, 99, 99, 0]);
        o[16] = 99;
        o[18] = 1;
        o[20] = 7;
    }
    single[134] = 31;
    single[145..155].copy_from_slice(b"SINGLE    ");
    let mut dump = vec![0xF0, 0x43, 0x00, 0x00, 0x01, 0x1B];
    dump.extend_from_slice(&single);
    dump.extend_from_slice(&[0, 0xF7]);
    let v = dx7::parse_sysex(&dump).unwrap();
    assert_eq!((v[0].name.as_str(), v[0].algorithm), ("SINGLE", 31));
}

#[test]
fn rejects_unknown_sizes_and_out_of_range_values() {
    assert_eq!(dx7::parse_sysex(&[0xF0, 0x43]), Err(Dx7Error::Unrecognized));
    let mut b = packed_voice(0, 0, b"BAD       ");
    b[0] = 120; // R1 が 99 を超える
    assert_eq!(dx7::parse_sysex(&b), Err(Dx7Error::BadValue { voice: 0 }));
    // 文は日本語・英語とも出る
    let e = Dx7Error::BadValue { voice: 2 };
    assert!(pikopiko::text::InLang(&e, "ja").to_string().contains('3'));
    assert!(pikopiko::text::InLang(&e, "en").to_string().contains("3"));
}

/// DX7 の取扱説明書にあるキャリアの数（1 番は 2、5 番は 3、16〜18 番は 1、19・20 番は 3、21〜23 番は 4、
/// 24・25 番は 5、32 番は 6）と合う。
#[test]
fn carrier_counts_match_the_dx7_manual() {
    let n = |a: u8| dx7::carriers(a - 1).count_ones();
    assert_eq!(n(1), 2);
    assert_eq!(n(5), 3);
    for a in [16, 17, 18] {
        assert_eq!(n(a), 1, "algorithm {a}");
    }
    for a in [19, 20] {
        assert_eq!(n(a), 3, "algorithm {a}");
    }
    for a in [21, 22, 23] {
        assert_eq!(n(a), 4, "algorithm {a}");
    }
    for a in [24, 25] {
        assert_eq!(n(a), 5, "algorithm {a}");
    }
    assert_eq!(n(32), 6);
    // どのアルゴリズムも OP1 はキャリア（一番下）
    for a in 0..32 {
        assert!(dx7::carriers(a) & 1 == 1, "algorithm {}", a + 1);
    }
}

#[test]
fn macro_names_are_valid() {
    assert_eq!(dx7::macro_name("E.PIANO 1"), "e_piano_1");
    assert_eq!(dx7::macro_name("1st BRASS"), "dx7_1st_brass");
    assert_eq!(dx7::macro_name("..."), "dx7_voice");
}

fn render(src: &str) -> Vec<f32> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}\n{src}");
    pikopiko::synth::render(&song.unwrap(), 44_100, 0)
        .iter()
        .map(|f| f[0])
        .collect()
}

/// 32 個のアルゴリズムのどれの音色も、MML として読めて、有限で、音が出る。
#[test]
fn every_algorithm_converts_to_audible_mml() {
    for a in 0..32u8 {
        let v = &dx7::parse_sysex(&packed_voice(a, 5, b"TEST      ")).unwrap()[0];
        let mml = dx7::to_mml(v, "test");
        let src = format!("#synth va\n{mml}A t120 $test o3 l2 c e\n");
        let pcm = render(&src);
        assert!(pcm.iter().all(|x| x.is_finite()), "algorithm {}", a + 1);
        let peak = pcm.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(peak > 0.02 && peak < 4.0, "algorithm {}: {peak}", a + 1);
    }
}

#[test]
fn conversion_keeps_the_wiring_ratios_and_feedback() {
    let v = &dx7::parse_sysex(&packed_voice(4, 7, b"E.PIANO 1 ")).unwrap()[0];
    let mml = dx7::to_mml(v, "e_piano_1");
    assert!(mml.contains("%fmx_algo=36 "), "{mml}");
    assert!(mml.contains("%fmx_fb=100 "), "{mml}");
    assert!(mml.contains("%fmx1_ratio=100 "), "{mml}");
    assert!(mml.contains("%fmx2_ratio=200 "), "{mml}");
    // アルゴリズム 5 のキャリアは OP1・OP3・OP5。OP1 の出力 99 は音量 100
    assert!(mml.contains("%fmx1_level=100 "), "{mml}");
    assert!(mml.contains("%fmx1_env=0 "), "{mml}");
}

/// DX7 のアルゴリズムの表は PikoPiko の表とは別の番号（32〜）で、同じパラメータでも音が違う。
#[test]
fn dx7_table_differs_from_the_native_table() {
    let song = |algo: u32| {
        format!(
            "#synth va\nA t120 @15 %fmx_ops=6 %fmx_algo={algo} %cutoff=127 %fmx2_level=60 %fmx3_level=60 %fmx4_level=60 %fmx5_level=60 %fmx6_level=60 o3 l1 a"
        )
    };
    // 1 番と 2 番は帰還の位置だけが違う（帰還が 0 だと同じ音）
    assert!(render(&song(0)) != render(&song(32)));
    assert!(render(&song(32)) == render(&song(33)));
    let fb = |algo: u32| render(&song(algo).replace("%cutoff=127", "%cutoff=127 %fmx_fb=60"));
    assert!(fb(32) != fb(33));
}
