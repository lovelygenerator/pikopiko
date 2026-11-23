//! 効果音が使う音色も、登録のとき（再生の前）に知らせる。BGM が使わなくても、効果音が
//! ウェーブテーブルを使えば、鳴らす前に表ができている。表はプロセスで共有するので、テストは 1 つだけにする。
#![cfg(feature = "va")]

use pikopiko::synth::va::wavetables_built;
use std::sync::Arc;

#[test]
fn sfx_tones_are_announced_when_registered() {
    let compile = |src: &str| {
        let (song, diags) = pikopiko::synth::compile(src);
        assert!(diags.is_empty(), "{diags:?}");
        song.unwrap()
    };
    let bgm = compile("#synth va\nA t140 @1 o4 c4 d4\n");
    let sfx = compile("#synth va\nA t140 @13 %wt=2 o5 c8\n");
    let mut player = pikopiko::synth::player(Arc::new(bgm), 48_000);
    assert!(!wavetables_built());
    player.register_sfx(&sfx).unwrap();
    assert!(wavetables_built(), "効果音の音色が登録で知らされていない");
}
