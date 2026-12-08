//! VGM への書き出し：ヘッダー・ループ・GD3、レジスタの書き込みが `Sequencer` の動きと一致すること。
#![cfg(feature = "vgm")]

use pikopiko::export::binary::encode;
use pikopiko::export::vgm::{encode_vgm, VgmError, SAMPLE_RATE};
use pikopiko::synth::{ay_config, compile};
use pikopiko::Song;
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::synth::ay::{AySynth, AyVariant};

fn song(src: &str) -> Song {
    let (s, d) = compile(src);
    assert!(
        d.iter().all(|d| d.severity != pikopiko::Severity::Error),
        "{d:?}"
    );
    s.unwrap()
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

const SRC: &str = "#synth ay-3-8912
#title ドレミ
#composer たろう
#comment てすと
@env fade = 15 12 9 6 3 0
A t150 o4 l8 @env fade c d e f g4
B o3 l4 c g c g
";

/// コマンド列を再生して、サンプルごとのレジスタの状態を作る（`(サンプル, 登録された R13 の書き込みの回数)` つき）。
fn replay(vgm: &[u8], total: usize) -> Vec<[u8; 14]> {
    let data_start = 0x34 + u32_at(vgm, 0x34) as usize;
    let mut regs = [0u8; 14];
    let mut states = Vec::new();
    let mut pos = data_start;
    let mut t = 0usize;
    loop {
        match vgm[pos] {
            0xa0 => {
                regs[vgm[pos + 1] as usize] = vgm[pos + 2];
                pos += 3;
            }
            0x61 => {
                let n = u16::from_le_bytes([vgm[pos + 1], vgm[pos + 2]]) as usize;
                for _ in 0..n {
                    states.push(regs);
                }
                t += n;
                pos += 3;
            }
            0x66 => break,
            c => panic!("知らない命令 {c:#x}"),
        }
    }
    assert_eq!(t, total);
    states
}

#[test]
fn header_gd3_and_chip() {
    let s = song(SRC);
    let v = encode_vgm(&s).unwrap();
    assert_eq!(&v[0..4], b"Vgm ");
    assert_eq!(u32_at(&v, 0x04) as usize, v.len() - 4);
    assert_eq!(u32_at(&v, 0x08), 0x161);
    assert_eq!(u32_at(&v, 0x74), 1_773_400);
    assert_eq!(v[0x78], 0x01);
    assert_eq!(u32_at(&v, 0x1c), 0, "ループなし");
    // GD3：曲名・作曲者・注釈が UTF-16LE で入る
    let gd3 = 0x14 + u32_at(&v, 0x14) as usize;
    assert_eq!(&v[gd3..gd3 + 4], b"Gd3 ");
    let body = &v[gd3 + 12..];
    let text: Vec<u16> = body
        .chunks(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let all = String::from_utf16_lossy(&text);
    assert!(all.contains("ドレミ") && all.contains("たろう") && all.contains("てすと"));
    assert!(all.contains("AY-3-8912") && all.contains("pikopiko"));
    // ym2149 はチップの種類が違う
    let y = encode_vgm(&song(&SRC.replace("ay-3-8912", "ym2149"))).unwrap();
    assert_eq!(y[0x78], 0x10);
}

#[test]
fn registers_match_the_sequencer_sample_by_sample() {
    let s = song(SRC);
    let v = encode_vgm(&s).unwrap();
    let total = u32_at(&v, 0x18) as usize;
    let states = replay(&v, total);
    assert_eq!(states.len(), total);

    let bin = encode(&s).unwrap();
    let mut synth = AySynth::new(
        ay_config(AyVariant::Ay, s.primary_synth()),
        SAMPLE_RATE,
        s.tracks.len(),
    );
    let mut seq = Sequencer::<3>::new(&bin, SAMPLE_RATE).unwrap();
    let mut i = 0;
    while seq.step(&mut synth) {
        for r in 0..14u8 {
            assert_eq!(
                states[i][r as usize],
                synth.read_register(r),
                "サンプル {i} R{r}"
            );
        }
        i += 1;
    }
    assert_eq!(i, total);
    assert!(total > SAMPLE_RATE as usize, "1 秒より長い曲");
}

#[test]
fn loop_point_is_written() {
    let s = song("#synth ay-3-8912\nA t150 o4 l8 c d e f * g a b >c<\n");
    let v = encode_vgm(&s).unwrap();
    let total = u32_at(&v, 0x18);
    let loop_samples = u32_at(&v, 0x20);
    assert!(u32_at(&v, 0x1c) > 0);
    assert!(loop_samples > 0 && loop_samples < total);
    // ループの位置のコマンドは、全レジスタの書き込みから始まる
    let at = 0x1c + u32_at(&v, 0x1c) as usize;
    for r in 0..14u8 {
        assert_eq!(&v[at + r as usize * 3..at + r as usize * 3 + 2], &[0xa0, r]);
    }
    // ループなしの曲は 0
    let plain = encode_vgm(&song("#synth ay-3-8912\nA o4 c d e\n")).unwrap();
    assert_eq!(u32_at(&plain, 0x1c), 0);
    assert_eq!(u32_at(&plain, 0x20), 0);
}

#[test]
fn only_register_synths_can_be_written() {
    let e = encode_vgm(&song("A o4 c d e\n")).unwrap_err();
    assert!(matches!(e, VgmError::UnsupportedSynth(ref n) if n == "basic"));
    assert!(e.to_string().contains("basic"));
    let e = encode_vgm(&song("#synth buzzer\nA o4 c\n")).unwrap_err();
    assert!(matches!(e, VgmError::UnsupportedSynth(_)));
}

#[test]
fn identical_writes_are_dropped() {
    // 同じ音の連続でレジスタが変わらない間は書き込みを増やさない
    let a = encode_vgm(&song("#synth ay-3-8912\nA o4 l1 c\n")).unwrap();
    let b = encode_vgm(&song("#synth ay-3-8912\nA o4 l1 c r\n")).unwrap();
    assert!(b.len() < a.len() + 40);
}
