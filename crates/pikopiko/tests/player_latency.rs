//! 音源の遅れ（`Synth::latency_frames`）を `Player` が打ち消すことを確かめる。
//!
//! 先読みのリミッターのように、音を作ってから出てくるまでに遅れがある音源は、再生側が最初に遅れの
//! 分だけ先に進めて出力を捨てる。すると音は曲の時刻どおりに聞こえ、曲の長さは遅れのない音源と同じ
//! （遅れは `tail_frames` に含め、先に進めた分と相殺する）。

use pikopiko::player::{render_to_vec_with, Player};
use pikopiko::Synth;
use std::collections::VecDeque;
use std::sync::Arc;

const SR: u32 = 8000;

/// 音を鳴らしている間 0.5、そうでなければ 0 を、`latency` フレーム遅れて返すテスト用音源。
struct Delayed {
    latency: usize,
    extra_tail: u32,
    on: bool,
    line: VecDeque<f32>,
}

impl Delayed {
    fn new(latency: usize, extra_tail: u32) -> Self {
        Delayed {
            latency,
            extra_tail,
            on: false,
            line: std::iter::repeat_n(0.0, latency).collect(),
        }
    }
}

impl Synth for Delayed {
    fn channels(&self) -> usize {
        1
    }
    fn reset(&mut self) {
        self.on = false;
        self.line = std::iter::repeat_n(0.0, self.latency).collect();
    }
    fn set_tone(&mut self, _: usize, _: u8) {}
    fn set_param(&mut self, _: usize, _: u8, _: u32) {}
    fn note_on(&mut self, _: usize, _: u8, _: u8) {
        self.on = true;
    }
    fn note_off(&mut self, _: usize) {
        self.on = false;
    }
    fn set_volume(&mut self, _: usize, _: u8) {}
    fn set_pitch(&mut self, _: usize, _: i32) {}
    fn next(&mut self, _: u32) -> [f32; 2] {
        self.line.push_back(if self.on { 0.5 } else { 0.0 });
        let v = self.line.pop_front().unwrap_or(0.0);
        [v, v]
    }
    fn tail_frames(&self) -> u32 {
        self.latency as u32 + self.extra_tail
    }
    fn latency_frames(&self) -> u32 {
        self.latency as u32
    }
}

fn song(src: &str) -> Arc<pikopiko::Song> {
    Arc::new(pikopiko::compile(src).unwrap())
}

#[test]
fn player_removes_the_delay_of_the_synth() {
    let s = song("A t240 c4");
    let delayed = render_to_vec_with(&s, SR, Box::new(Delayed::new(40, 100)));
    let plain = render_to_vec_with(&s, SR, Box::new(Delayed::new(0, 100)));
    // 音は曲の時刻から鳴り（遅れの分ずれない）、曲の長さも同じ
    assert_eq!(delayed[0], [0.5, 0.5]);
    assert_eq!(delayed.len(), plain.len());
    assert_eq!(delayed, plain);
}

#[test]
fn delay_is_removed_only_once_at_the_start() {
    // 描画を細かく区切っても、先に進める分は最初の 1 回だけ
    let s = song("A t240 c4");
    let whole = render_to_vec_with(&s, SR, Box::new(Delayed::new(40, 100)));
    let mut p = Player::with_synth(s.clone(), SR, Box::new(Delayed::new(40, 100)));
    let mut out = Vec::new();
    let mut buf = [[0.0f32; 2]; 7];
    while !p.is_finished() {
        let n = p.render_counted(&mut buf);
        out.extend_from_slice(&buf[..n]);
    }
    assert_eq!(out, whole);
}
