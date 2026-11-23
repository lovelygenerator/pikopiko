//! kira で BGM と効果音を鳴らす例。
//!
//! ```sh
//! cargo run -p pikopiko --example kira_play --features kira,cpal
//! ```
//!
//! BGM（ループ）を鳴らしながら効果音を重ね、テンポを上げ、パートを消し、
//! 最後にフェードアウトして止める。

use std::sync::Arc;
use std::thread::sleep;
use std::time::Duration;

use kira::{AudioManager, AudioManagerSettings, DefaultBackend, Tween};
use pikopiko::player::kira::{static_sound_data, PikoSoundData};

const BGM: &str = "
@env pluck = 15 13 11 9 8 7 6 5 4 3 2 1 0
@env soft  = 6 10 13 15 * 14 / 10:4 6:4 3:4 1:4
@env hat   = 15 8 4 2 0
A t132 @env pluck o5 l8 v13 c e g >c< b g e d * [c e g >c< b g e d]2 [f a >c< a g b >d< b]2
B @env soft o3 l4 v11 q6 c g f g * [c g f g]2 [f >c< g >d<]2
C @env hat @4 o7 l8 v9 [c c c c]2 * [c c c c]8
";

const COIN: &str = "@env d = 15 12 9 6 3 0\nA t240 @env d @1 o6 l32 b >e4";

fn tween(ms: u64) -> Tween {
    Tween {
        duration: Duration::from_millis(ms),
        ..Tween::default()
    }
}

fn main() {
    let mut manager = AudioManager::<DefaultBackend>::new(AudioManagerSettings::default())
        .expect("cannot open the audio device");

    let bgm = Arc::new(pikopiko::compile(BGM).expect("the BGM MML has errors"));
    let mut handle = manager
        .play(
            PikoSoundData::new(bgm)
                .looping(true)
                .fade_in_tween(tween(1000)),
        )
        .unwrap();

    // 効果音は事前レンダリングして StaticSoundData で鳴らす
    let coin = static_sound_data(&pikopiko::compile(COIN).unwrap(), 48_000);

    println!("BGM (fade in)");
    sleep(Duration::from_secs(4));
    for _ in 0..3 {
        println!("sound effect");
        manager.play(coin.clone()).unwrap();
        sleep(Duration::from_millis(600));
    }
    println!("tempo x1.25");
    handle.set_tempo_scale(1.25).unwrap();
    sleep(Duration::from_secs(3));
    println!("mute the hi-hat (C)");
    handle.set_mute(2, true).unwrap();
    sleep(Duration::from_secs(3));
    println!("pause and resume");
    handle.pause(tween(300));
    sleep(Duration::from_secs(1));
    handle.resume(tween(300));
    sleep(Duration::from_secs(3));
    println!("fade out");
    handle.stop(tween(2000));
    sleep(Duration::from_millis(2500));
    println!(
        "looped {} time(s), last position {} tick",
        handle.loops_done(),
        handle.position()
    );
}
