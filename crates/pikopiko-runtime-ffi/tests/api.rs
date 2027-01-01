//! C の口を Rust から呼ぶ試験：呼ぶ側が渡したメモリで鳴らした音が、ランタイムを直接使った音と同じこと、
//! 誤りの数、操作と通知。

#![allow(unsafe_code)]

use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::synth::ay::{AyConfig, AySynth};
use pikopiko_runtime_ffi::*;

const SR: u32 = 22_050;

/// MML を翻訳してイベント列バイナリにする。
fn binary(src: &str) -> Vec<u8> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.iter().all(|d| !d.is_error()), "{diags:?}");
    pikopiko::export::binary::encode(&song.unwrap()).unwrap()
}

/// 揃えた作業用のメモリ（8 バイトの倍数の番地）。
fn memory() -> Vec<u64> {
    vec![0u64; piko_rt_state_size().div_ceil(8) + 1]
}

/// `mem` に状態を作る。
fn init(mem: &mut [u64], data: &[u8], synth: PikoRtSynth) -> Result<*mut PikoRt, PikoRtStatus> {
    let mut rt = std::ptr::null_mut();
    // SAFETY: `mem` と `data` は試験の間ずっと有効で、`rt` は書ける場所。
    let st = unsafe {
        piko_rt_init(
            mem.as_mut_ptr().cast(),
            mem.len() * 8,
            data.as_ptr(),
            data.len(),
            SR,
            synth as u32,
            &mut rt,
        )
    };
    if st == PikoRtStatus::Ok {
        Ok(rt)
    } else {
        Err(st)
    }
}

const SONG: &str = "#synth ay\nA t180 @mark top o4 l8 c d e f g a b > c\nB t180 o3 l4 c g c g";

#[test]
fn state_size_and_alignment_are_reported() {
    assert!(piko_rt_state_size() > 0);
    assert!(piko_rt_state_align().is_power_of_two());
    assert!(piko_rt_state_align() <= 8);
}

/// 渡したメモリで鳴らした音は、ランタイムを直接使った音とサンプル単位で同じ。
#[test]
fn sound_matches_the_runtime() {
    let data = binary(SONG);
    let mut mem = memory();
    let rt = init(&mut mem, &data, PikoRtSynth::Auto).unwrap();
    let frames = 20_000;
    let mut got = vec![0.0f32; frames * 2];
    // SAFETY: `rt` は作った状態、`got` は `frames * 2` 個。
    assert_eq!(
        unsafe { piko_rt_render_f32(rt, got.as_mut_ptr(), frames) },
        PikoRtStatus::Ok
    );
    let mut seq = Sequencer::<8>::new(&data, SR).unwrap();
    let tracks = usize::from(seq.header().tracks);
    let mut synth = AySynth::new(AyConfig::ay(), SR, tracks);
    let mut want = vec![[0.0f32; 2]; frames];
    seq.render(&mut synth, &mut want);
    let want: Vec<f32> = want.iter().flatten().copied().collect();
    assert_eq!(got, want);
    assert!(got.iter().any(|x| x.abs() > 0.01));
    // int16_t の描き出しは、同じ音を ±32767 にしたもの
    let mut mem2 = memory();
    let rt2 = init(&mut mem2, &data, PikoRtSynth::Ay).unwrap();
    let mut pcm = vec![0i16; frames * 2];
    // SAFETY: 同上。
    assert_eq!(
        unsafe { piko_rt_render_i16(rt2, pcm.as_mut_ptr(), frames) },
        PikoRtStatus::Ok
    );
    for (a, b) in pcm.iter().zip(&want) {
        assert_eq!(*a, (b.clamp(-1.0, 1.0) * 32767.0) as i16);
    }
}

/// 効果音音源 sfx（`sfx` 機能）は `AUTO` では選ばず、指定すればランタイムの `SfxSynth` と同じ音を鳴らす。
#[cfg(feature = "sfx")]
#[test]
fn sfx_is_chosen_explicitly() {
    use pikopiko_runtime::synth::sfx::SfxSynth;
    let data = binary("#synth sfx\nA t150 @1 %pan=4 o4 l8 c r e\nB @6 o3 l4 r c");
    let mut mem = memory();
    assert_eq!(
        init(&mut mem, &data, PikoRtSynth::Auto).err(),
        Some(PikoRtStatus::UnknownSynth)
    );
    let rt = init(&mut mem, &data, PikoRtSynth::Sfx).unwrap();
    let frames = 20_000;
    let mut got = vec![0.0f32; frames * 2];
    // SAFETY: `rt` は作った状態、`got` は `frames * 2` 個。
    assert_eq!(
        unsafe { piko_rt_render_f32(rt, got.as_mut_ptr(), frames) },
        PikoRtStatus::Ok
    );
    let mut seq = Sequencer::<8>::new(&data, SR).unwrap();
    let mut synth = SfxSynth::<8>::new(SR, usize::from(seq.header().tracks));
    let mut want = vec![[0.0f32; 2]; frames];
    seq.render(&mut synth, &mut want);
    let want: Vec<f32> = want.iter().flatten().copied().collect();
    assert_eq!(got, want);
    assert!(got.iter().any(|x| x.abs() > 0.01));
}

#[test]
fn errors_are_reported_as_numbers() {
    let data = binary(SONG);
    let mut mem = memory();
    // 小さいメモリ
    let mut rt = std::ptr::null_mut();
    // SAFETY: 試験の値は有効なポインター。
    let st = unsafe {
        piko_rt_init(
            mem.as_mut_ptr().cast(),
            8,
            data.as_ptr(),
            data.len(),
            SR,
            0,
            &mut rt,
        )
    };
    assert_eq!(st, PikoRtStatus::SmallMemory);
    // 揃っていない番地
    // SAFETY: 1 バイトずらしても `mem` の中。
    let st = unsafe {
        piko_rt_init(
            mem.as_mut_ptr().cast::<u8>().add(1),
            piko_rt_state_size(),
            data.as_ptr(),
            data.len(),
            SR,
            0,
            &mut rt,
        )
    };
    assert_eq!(st, PikoRtStatus::Misaligned);
    // NULL
    // SAFETY: NULL を渡して断られることを確かめる。
    let st = unsafe {
        piko_rt_init(
            std::ptr::null_mut(),
            0,
            data.as_ptr(),
            data.len(),
            SR,
            0,
            &mut rt,
        )
    };
    assert_eq!(st, PikoRtStatus::NullArgument);
    // 壊れたバイナリ・知らない音源の値
    assert_eq!(
        init(&mut mem, &[1, 2, 3], PikoRtSynth::Auto).err(),
        Some(PikoRtStatus::BadBinary)
    );
    let mut rt = std::ptr::null_mut();
    // SAFETY: 有効なポインター。
    let st = unsafe {
        piko_rt_init(
            mem.as_mut_ptr().cast(),
            mem.len() * 8,
            data.as_ptr(),
            data.len(),
            SR,
            99,
            &mut rt,
        )
    };
    assert_eq!(st, PikoRtStatus::UnknownSynth);
    // ヘッダーが音源を決めない曲は、音源を選ぶ
    let sn = binary("#synth sn76489\nA o4 c d e");
    assert_eq!(
        init(&mut mem, &sn, PikoRtSynth::Auto).err(),
        Some(PikoRtStatus::UnknownSynth)
    );
    // 組み込んだ音源だけ鳴らせる（クレートの機能）
    let built = |r: Result<*mut PikoRt, PikoRtStatus>| {
        if cfg!(feature = "sn76489") {
            assert!(r.is_ok());
        } else {
            assert_eq!(r.err(), Some(PikoRtStatus::UnsupportedSynth));
        }
    };
    built(init(&mut mem, &sn, PikoRtSynth::Sn76489));
    // 範囲を書いた音源が 1 つなら割り当て表の名前で選び、組み合わせた曲は断る
    let ranged = binary("#synth sn76489 B-D\nB o4 c d e");
    built(init(&mut mem, &ranged, PikoRtSynth::Auto));
    let multi = binary("#synth ay A-C\n#synth sn76489 D\nA c\nD c");
    assert_eq!(
        init(&mut mem, &multi, PikoRtSynth::Auto).err(),
        Some(PikoRtStatus::MultiSynth)
    );
}

#[test]
fn transport_and_notices() {
    let data = binary(SONG);
    let mut mem = memory();
    let rt = init(&mut mem, &data, PikoRtSynth::Auto).unwrap();
    let mut buf = vec![0i16; 2 * 1024];
    // SAFETY: `rt` は作った状態、`buf` は 1024 フレーム分。
    unsafe {
        assert_eq!(
            piko_rt_set_notify(rt, PIKO_RT_NOTIFY_BAR | PIKO_RT_NOTIFY_FINISHED),
            PikoRtStatus::Ok
        );
        assert_eq!(piko_rt_pause(rt), PikoRtStatus::Ok);
        piko_rt_render_i16(rt, buf.as_mut_ptr(), 1024);
        assert!(buf.iter().all(|&x| x == 0), "一時停止中は無音");
        assert_eq!(piko_rt_position(rt), 0);
        assert_eq!(piko_rt_play(rt), PikoRtStatus::Ok);
        assert_eq!(piko_rt_set_tempo_scale(rt, 2000), PikoRtStatus::Ok);
        assert_eq!(piko_rt_set_tempo_scale(rt, 1), PikoRtStatus::OutOfRange);
        assert_eq!(piko_rt_set_transpose(rt, 99), PikoRtStatus::OutOfRange);
        assert_eq!(piko_rt_jump_to_marker(rt, 7, 0), PikoRtStatus::OutOfRange);
        assert_eq!(piko_rt_jump_to_marker(rt, 0, 9), PikoRtStatus::OutOfRange);
        let mut kinds = Vec::new();
        for _ in 0..200 {
            piko_rt_render_i16(rt, buf.as_mut_ptr(), 1024);
            let mut n = PikoRtNotice {
                kind: PikoRtNoticeKind::Bar,
                a: 0,
                b: 0,
            };
            while piko_rt_poll_notice(rt, &mut n) == 1 {
                kinds.push(n.kind);
            }
            if piko_rt_is_finished(rt) == 1 {
                break;
            }
        }
        assert_eq!(piko_rt_is_finished(rt), 1);
        assert!(kinds.contains(&PikoRtNoticeKind::Bar));
        assert_eq!(kinds.last(), Some(&PikoRtNoticeKind::Finished));
        // 終わった曲は play で頭から
        assert_eq!(piko_rt_play(rt), PikoRtStatus::Ok);
        piko_rt_render_i16(rt, buf.as_mut_ptr(), 1024);
        assert_eq!(piko_rt_is_finished(rt), 0);
        assert!(piko_rt_position(rt) > 0);
        assert_eq!(piko_rt_stop(rt), PikoRtStatus::Ok);
        piko_rt_render_i16(rt, buf.as_mut_ptr(), 1024);
        assert!(buf.iter().all(|&x| x == 0), "止めた後は無音");
        // NULL は断る
        assert_eq!(
            piko_rt_play(std::ptr::null_mut()),
            PikoRtStatus::NullArgument
        );
        assert_eq!(
            piko_rt_poll_notice(std::ptr::null_mut(), std::ptr::null_mut()),
            -1
        );
    }
}
