//! 音源の束 `Rack` の約束：トラックの振り分け、1 つの音源だけなら音が同じこと、マスクの直し方、遅れの調整、
//! トラックごとに分けた音の並べ直し。

use pikopiko_runtime::rack::{Rack, RackError, Route, MAX_SYNTHS};
use pikopiko_runtime::synth::ay::{AyConfig, AySynth};
use pikopiko_runtime::Synth;

/// 呼ばれた操作を覚え、鳴らしているチャンネルの番号を音として出す音源。
struct Probe {
    channels: usize,
    /// 出す値の倍率（音源を見分けるため）。
    scale: f32,
    /// 鳴っているチャンネル（ビット）。
    on: u32,
    /// 最後の `next` に来たマスク。
    last_mask: u32,
    /// 最後の効果音のマスク。
    sfx_mask: u32,
    latency: u32,
    tracks: bool,
    /// 音を出すまでの遅れを再現する待ち行列（`latency` フレーム遅らせる）。
    queue: Vec<[f32; 2]>,
    /// 何フレーム目か（遅れの試験で、出す値を時刻にする）。
    frame: u32,
    impulse_at: Option<u32>,
}

impl Probe {
    fn new(channels: usize, scale: f32) -> Self {
        Self {
            channels,
            scale,
            on: 0,
            last_mask: 0,
            sfx_mask: 0,
            latency: 0,
            tracks: false,
            queue: Vec::new(),
            frame: 0,
            impulse_at: None,
        }
    }
}

impl Synth for Probe {
    fn channels(&self) -> usize {
        self.channels
    }
    fn reset(&mut self) {
        self.on = 0;
        self.frame = 0;
        self.queue.clear();
    }
    fn set_tone(&mut self, _: usize, _: u8) {}
    fn set_param(&mut self, _: usize, _: u8, _: u32) {}
    fn note_on(&mut self, ch: usize, _: u8, _: u8) {
        self.on |= 1 << ch;
        if self.impulse_at.is_none() {
            self.impulse_at = Some(self.frame);
        }
    }
    fn note_off(&mut self, ch: usize) {
        self.on &= !(1 << ch);
    }
    fn set_volume(&mut self, _: usize, _: u8) {}
    fn set_pitch(&mut self, _: usize, _: i32) {}
    fn next(&mut self, audible: u32) -> [f32; 2] {
        self.last_mask = audible;
        // 鳴らした最初のフレームだけ 1 を出す（遅れを測るため）
        let x = if self.impulse_at == Some(self.frame) {
            self.scale
        } else {
            0.0
        };
        self.frame += 1;
        self.queue.push([x, x]);
        if self.queue.len() > self.latency as usize {
            self.queue.remove(0)
        } else {
            [0.0; 2]
        }
    }
    fn next_tracks(&mut self, audible: u32, out: &mut [[f32; 2]]) -> bool {
        if !self.tracks {
            return false;
        }
        self.last_mask = audible;
        for (ch, o) in out.iter_mut().enumerate().take(self.channels) {
            let v = if self.on & (1 << ch) != 0 {
                self.scale * (ch as f32 + 1.0)
            } else {
                0.0
            };
            *o = [v, v];
        }
        true
    }
    fn latency_frames(&self) -> u32 {
        self.latency
    }
    fn set_sfx_mask(&mut self, mask: u32) {
        self.sfx_mask = mask;
    }
    fn wave_partner(&self, ch: usize) -> Option<usize> {
        // 0 と 1 が共有している音源のふり
        match ch {
            0 => Some(1),
            1 => Some(0),
            _ => None,
        }
    }
}

type ProbeRack = Rack<Box<Probe>, Vec<[f32; 2]>>;

/// 音源 0 に 2 チャンネル、音源 1 に 3 チャンネル。トラックは 0,1,0,1,1 の順に割り当てる
/// （隠れたトラックで音源が交互に並ぶ場合を表す）。
fn mixed() -> ProbeRack {
    let mut rack = ProbeRack::new();
    assert_eq!(rack.push(Box::new(Probe::new(2, 1.0))), Ok(0));
    assert_eq!(rack.push(Box::new(Probe::new(3, 10.0))), Ok(1));
    for s in [0, 1, 0, 1, 1] {
        rack.route(s).unwrap();
    }
    rack
}

#[test]
fn routes_follow_each_synths_own_order() {
    let rack = mixed();
    assert_eq!(rack.channels(), 5);
    let routes: Vec<Route> = (0..5).map(|t| rack.route_of(t).unwrap()).collect();
    assert_eq!(
        routes,
        vec![
            Route {
                synth: 0,
                channel: 0
            },
            Route {
                synth: 1,
                channel: 0
            },
            Route {
                synth: 0,
                channel: 1
            },
            Route {
                synth: 1,
                channel: 1
            },
            Route {
                synth: 1,
                channel: 2
            },
        ]
    );
    assert_eq!(rack.route_of(5), None);
}

#[test]
fn note_on_goes_to_the_routed_channel() {
    let mut rack = mixed();
    rack.note_on(2, 60, 15);
    rack.note_on(4, 60, 15);
    rack.note_on(9, 60, 15); // 対応表にないトラックは何もしない
    assert_eq!(rack.synth_mut(0).unwrap().on, 0b10);
    assert_eq!(rack.synth_mut(1).unwrap().on, 0b100);
}

#[test]
fn masks_are_translated_per_synth() {
    let mut rack = mixed();
    // トラック 1・2 だけ鳴らす
    let _ = rack.next(0b00110);
    assert_eq!(rack.synth_mut(0).unwrap().last_mask, 0b10);
    assert_eq!(rack.synth_mut(1).unwrap().last_mask, 0b01);
    // 効果音がトラック 0 と 4 を借りる
    rack.set_sfx_mask(0b10001);
    assert_eq!(rack.synth_mut(0).unwrap().sfx_mask, 0b001);
    assert_eq!(rack.synth_mut(1).unwrap().sfx_mask, 0b100);
}

#[test]
fn wave_partner_is_mapped_back_to_tracks() {
    let rack = mixed();
    // 音源 0 のチャンネル 0（トラック 0）の相手はチャンネル 1（トラック 2）
    assert_eq!(rack.wave_partner(0), Some(2));
    // 音源 1 のチャンネル 0（トラック 1）の相手はチャンネル 1（トラック 3）
    assert_eq!(rack.wave_partner(1), Some(3));
    assert_eq!(rack.wave_partner(4), None);
}

#[test]
fn limits_are_reported() {
    let mut rack = ProbeRack::new();
    for _ in 0..MAX_SYNTHS {
        rack.push(Box::new(Probe::new(1, 1.0))).unwrap();
    }
    assert_eq!(
        rack.push(Box::new(Probe::new(1, 1.0))),
        Err(RackError::TooManySynths)
    );
    rack.route(0).unwrap();
    assert_eq!(rack.route(0), Err(RackError::NoFreeChannel(0)));
    assert_eq!(rack.route(7), Err(RackError::NoSuchSynth(7)));
}

#[test]
fn single_synth_sounds_the_same() {
    // 内蔵の AY をそのままと、束に 1 つだけ入れたもので、同じ操作の音がサンプル単位で同じ
    let mut alone = AySynth::new(AyConfig::ay(), 48_000, 3);
    let mut rack: Rack<Box<AySynth>> = Rack::new();
    rack.push(Box::new(AySynth::new(AyConfig::ay(), 48_000, 3)))
        .unwrap();
    for _ in 0..3 {
        rack.route(0).unwrap();
    }
    for (ch, key) in [(0, 60), (1, 64), (2, 67)] {
        alone.note_on(ch, key, 12);
        rack.note_on(ch, key, 12);
    }
    for i in 0..4_800 {
        let mask = if i > 2_400 { 0b101 } else { 0b111 };
        assert_eq!(alone.next(mask), rack.next(mask), "フレーム {i}");
    }
}

#[test]
fn latency_is_aligned_with_delay_buffers() {
    let mut rack = ProbeRack::new();
    rack.push(Box::new(Probe::new(1, 1.0))).unwrap();
    let mut slow = Probe::new(1, 10.0);
    slow.latency = 5;
    rack.push(Box::new(slow)).unwrap();
    rack.route(0).unwrap();
    rack.route(1).unwrap();
    assert_eq!(rack.latency_frames(), 5);
    assert_eq!(rack.delay_needed(0), 5);
    assert_eq!(rack.delay_needed(1), 0);
    rack.set_delay_buffer(0, vec![[0.0; 2]; rack.delay_needed(0) + 1]);
    // 同じフレームで両方を鳴らすと、遅らせた後は同じフレームに出る
    rack.note_on(0, 60, 15);
    rack.note_on(1, 60, 15);
    let out: Vec<f32> = (0..10).map(|_| rack.next(u32::MAX)[0]).collect();
    let hit: Vec<usize> = out
        .iter()
        .enumerate()
        .filter(|(_, v)| **v != 0.0)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(hit, vec![5], "{out:?}");
    assert_eq!(out[5], 11.0);
    // 遅らせる音源があるときは、トラックごとに分けた音は返さない
    let mut buf = [[0.0; 2]; 2];
    assert!(!rack.next_tracks(u32::MAX, &mut buf));
}

#[test]
fn next_tracks_are_reordered_to_song_tracks() {
    let mut rack = mixed();
    rack.synth_mut(0).unwrap().tracks = true;
    rack.synth_mut(1).unwrap().tracks = true;
    for t in 0..5 {
        rack.note_on(t, 60, 15);
    }
    let mut out = [[0.0; 2]; 5];
    assert!(rack.next_tracks(u32::MAX, &mut out));
    // 音源 0 は（チャンネル + 1）、音源 1 は 10 ×（チャンネル + 1）
    let left: Vec<f32> = out.iter().map(|o| o[0]).collect();
    assert_eq!(left, vec![1.0, 10.0, 2.0, 20.0, 30.0]);
    // 1 つでも対応しない音源があれば false
    rack.synth_mut(1).unwrap().tracks = false;
    assert!(!rack.next_tracks(u32::MAX, &mut out));
}

#[test]
fn skipped_tracks_do_nothing() {
    let mut rack = ProbeRack::new();
    rack.push(Box::new(Probe::new(1, 1.0))).unwrap();
    rack.push(Box::new(Probe::new(1, 10.0))).unwrap();
    rack.route(0).unwrap();
    assert_eq!(rack.skip(), Ok(1));
    rack.route(1).unwrap();
    assert_eq!(rack.channels(), 3);
    rack.note_on(1, 60, 15);
    assert_eq!(rack.synth_mut(0).unwrap().on, 0);
    assert_eq!(rack.synth_mut(1).unwrap().on, 0);
    rack.note_on(2, 60, 15);
    assert_eq!(rack.synth_mut(1).unwrap().on, 1);
    assert_eq!(rack.param(1, 0), None);
    rack.synth_mut(0).unwrap().tracks = true;
    rack.synth_mut(1).unwrap().tracks = true;
    let mut out = [[9.0; 2]; 3];
    assert!(rack.next_tracks(u32::MAX, &mut out));
    assert_eq!(out[1], [0.0; 2]);
}

/// マイコンの使い方（取扱説明書）：型の違う音源を借りた参照で束ねる。
#[test]
fn borrowed_synths_can_be_bundled() {
    let mut a = AySynth::new(AyConfig::ay(), 48_000, 1);
    let mut b = AySynth::new(AyConfig::ym(), 48_000, 1);
    let mut rack: Rack<&mut dyn Synth> = Rack::new();
    rack.push(&mut a).unwrap();
    rack.push(&mut b).unwrap();
    rack.route(0).unwrap();
    rack.route(1).unwrap();
    rack.note_on(1, 60, 12);
    assert!((0..2000).any(|_| rack.next(u32::MAX)[0] != 0.0));
}
