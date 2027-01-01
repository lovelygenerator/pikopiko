# マイコン・Wasm で鳴らす（イベント列バイナリ）

「解析は PC で、ランタイムは再生だけ」という使い方のために、曲を小さなバイナリに変換して、`no_std`・ヒープなしのランタイムで鳴らせる。形式の詳細は [binary-format.md](../binary-format.md)。

| 場所 | 使うクレート | 内容 |
| --- | --- | --- |
| PC（ビルド時） | `pikopiko` | MML → `Song` → バイナリ（`pikopiko::export::binary::encode`） |
| ランタイム | `pikopiko-runtime` | バイナリを再生する `Sequencer`、`Synth` トレイト、音源 `synth::ay`（AY-3-8912 / YM2149、`ay` 機能）・`synth::buzzer`（`buzzer` 機能）・`synth::sn76489`（TI SN76489、`sn76489` 機能）・`synth::apu2a03`（ファミコンの APU、`apu2a03` 機能）・`synth::scc`（コナミ SCC、`scc` 機能）・`synth::dmg`（ゲームボーイの APU、`dmg` 機能）・`synth::sfx`（効果音音源 `SfxSynth` と合成エンジン、`sfx` 機能）（`#![no_std]`、`alloc` なし） |

`ay` と `buzzer` は既定の機能に入っている。使う音源だけを選ぶなら `default-features = false` にして機能を並べる：

```toml
[dependencies]
pikopiko-runtime = { version = "0.4", default-features = false, features = ["ay"] }
```

PC のプログラムでランタイムの部品（`envelope`・`pitch`・`binary` など）を使うときは、`pikopiko-runtime` を別に書かなくても `pikopiko::runtime` で使える（`pikopiko` と同じ版になる）。

## PC で変換する

CLI で変換する：

```sh
pikopiko build bgm.mml -o bgm.bin
# bgm.bin に書き出した：40 バイト（ヘッダー 11、トラック A 29。後方参照なしなら 47 バイト）
```

容量の予算があるときは `--max-size` を付ける。超えるとバイナリは書き出したうえで、超過したバイト数を出して終了コード 1 で終わるので、ビルドの手順に入れておけば予算の超過に気づける。値はバイト数で、`16k` のように `k` を付けると 1024 倍。内訳（ヘッダー、エンベロープ表、トラックごと）を見て、どこを削るか決める。`--json` では `max_size` も出る。

```sh
pikopiko build bgm.mml -o bgm.bin --max-size 32
# bgm.bin に書き出した：40 バイト（…）
# pikopiko: 大きさが予算を超えた：40 バイト（予算 32 バイト、8 バイト超過）
```

`build.rs` で変換して、ファームウェアに埋め込むこともできる：

```rust
// build.rs（[build-dependencies] に pikopiko を入れる）
fn main() {
    let src = std::fs::read_to_string("music/bgm.mml").unwrap();
    let song = pikopiko::compile(&src).unwrap_or_else(|d| panic!("{d:?}"));
    let bytes = pikopiko::export::binary::encode(&song).unwrap();
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("bgm.bin");
    std::fs::write(out, bytes).unwrap();
    println!("cargo:rerun-if-changed=music/bgm.mml");
}
```

PC で鳴らすときのトラックのミキサーの値・`#bus`・`#out`（チップの音源でも書ける）は、バイナリでは使われず、音源の中で混ぜた音になる。`build` は W0122 で知らせる（ライブラリからは `export::binary::ignored_mixer`）。

## ランタイムで鳴らす

```rust
#![no_std]
use pikopiko_runtime::synth::ay::{AySynth, AyConfig};
use pikopiko_runtime::binary::Sequencer;

static BGM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/bgm.bin"));

let mut ay = AySynth::new(AyConfig::ay(), 22_050, 3);
let mut seq: Sequencer<'_, 3> = Sequencer::new(BGM, 22_050).unwrap(); // 3 = 扱えるトラック数の上限
seq.set_looping(true);

// 音声出力の割り込みなどで
let mut buf = [[0.0f32; 2]; 64];
seq.render(&mut ay, &mut buf);
```

| メソッド | 内容 |
| --- | --- |
| `Sequencer::new(bytes, sample_rate)` | バイト列を検査して準備する。壊れていれば `DecodeError` |
| `render(&mut synth, out)` | `out` を埋める。最初の呼び出しで音源を `reset` する |
| `set_looping(bool)` / `set_loop_limit(Option<u32>)` | ループ再生（ループ点 `*` へ戻る） |
| `set_audible(mask)` / `set_volume(v)` | チャンネルのミュート / 全体の音量 |
| `restart()` / `stop()` / `is_finished()` | 頭から / 止める / 終わったか（曲の終わりの後、音源の余韻を鳴らしている間は `false`） |
| `step(&mut synth)` | 1 サンプル分だけ進める（音源の `next` は呼ばない）。効果音の割り込みで使う（[効果音の割り込み（ランタイム）](#効果音の割り込みランタイム)） |
| `set_paused(bool)` / `is_paused()` | 一時停止（止めている間は時間が進まず無音） |
| `set_tempo_scale(倍率 × 1000)` | テンポ倍率（1000 が等倍、10〜100000） |
| `seek(tick)` | 指定の位置へ移動する（次の `render` の初めに。音色・パラメータ・テンポは移動先の状態にする） |
| `jump_to_marker(番号, JumpAt)` / `cancel_jump()` / `marker_tick(番号)` | マーカー（`@mark`、書いた順の番号）へ移動する。`JumpAt::Now`・`Beat`・`Bar`・`End` |
| `set_notify(mask)` / `poll_notice()` | 通知（`SeqNotice`：マーカー・小節・拍・ループ・移動・終わり）。16 個までためる |
| `header()` | 音源の番号、トラック数、時間の単位、長さ、ループ点、形式の版、4分音符の tick 数（`ppq`。いつも 10080）、マーカーの数（`markers`）、拍子（`meter`）、拡張ヘッダーのブロックの数（`extensions`） |

- 同じバイト列とサンプルレートなら、PC の `Player` で鳴らした音とサンプル単位で同じになる（回帰テストに使える）。
- 音源のクロックとステレオ配置はバイナリに入らない。ランタイムで `AyConfig` を決める。
- 操作の意味は PC の `Player` の `Command`（[効果音の割り込み・マーカー・通知](03-playback.md#効果音の割り込みマーカー通知)）と同じで、同じ操作をすれば同じ音と同じ通知になる。違いは 1 つ：終わった曲を `seek`・`jump_to_marker` で移動すると、`Sequencer` はそこから鳴らす（`Player` は一時停止になる）。
- シークは命令列を頭から読み直すので、曲の長さに比例して時間がかかる（音を作るより十分速い）。
- マーカーの名前はバイナリに入らない。名前から番号は PC 側の `Song::marker_index` で引いて、定数にしておく。
- 範囲再生とトラックごとのソロは `Sequencer` にはない（ミュートとソロは `set_audible` のビットで）。
- 曲の終わりの後も、音源の余韻（`Synth::tail_frames`。鳴り終わっていない効果音音源 `sfx` の音など）を鳴らし終えるまで鳴らす。終わりの通知 `Finished` は余韻を鳴らし終えたときに出る（`Player` の `Notice::Finished` は曲の終わりで出る）。余韻の無い音源（内蔵のチップ）では今までどおり曲の終わりで終わる。

```rust
use pikopiko_runtime::notice::{JumpAt, NoticeMask, SeqNotice};

seq.set_notify(NoticeMask::DEFAULT | NoticeMask::BAR);
// ボス戦に入ったら、次の小節の頭で 2 番目のマーカー（@mark boss）へ
seq.jump_to_marker(1, JumpAt::Bar);
while let Some(n) = seq.poll_notice() {
    match n {
        SeqNotice::Bar(bar) => { /* 小節に合わせた演出 */ }
        SeqNotice::Finished => { /* 曲が終わった */ }
        _ => {}
    }
}
```

## 音源を組み合わせた曲を鳴らす

範囲つきの `#synth` で音源を組み合わせた曲（[音源](05-synths.md#音源を組み合わせるpc)）のバイナリは、音源の割り当て表を持つ。表の名前を見て音源を作り、音源の束 `Rack` に並べて `Sequencer` に渡す。

```rust
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::rack::Rack;
use pikopiko_runtime::synth::ay::{AyConfig, AySynth};
use pikopiko_runtime::synth::sn76489::{Sn76489Synth, Sn76489Config};
use pikopiko_runtime::Synth;

let mut seq: Sequencer<'_, 8> = Sequencer::new(BGM, 22_050).unwrap();
// 音源は表の順に作る（チャンネルの数は synth_channels）。音源ごとに型が違うので、ここでは借りた参照で束ねる
let mut ay = AySynth::new(AyConfig::ay(), 22_050, seq.synth_channels(0));
let mut psg = Sn76489Synth::new(Sn76489Config::default(), 22_050, seq.synth_channels(1));
let mut rack: Rack<&mut dyn Synth> = Rack::new();
rack.push(&mut ay).unwrap();   // 表の 0 番（seq.synth_name(0) == Some("ay-3-8912")）
rack.push(&mut psg).unwrap();  // 表の 1 番
seq.route_rack(&mut rack).unwrap();
seq.render(&mut rack, &mut buf);
```

- 表を持たないバイナリ（音源が 1 つの曲）は `header().synths` が 0。今までどおり音源を 1 つ渡せばよい。
- 遅れのある音源（PC の拡張音源）を混ぜたときは、`Rack::delay_needed` の長さの場所を `Rack::set_delay_buffer` で渡す。マイコンの内蔵音源は遅れがないので要らない。
- 音源のオプション（クロックなど）はバイナリに入らない。音源を作るときに決める。
- 組み合わせた曲でも効果音を割り込ませられる。効果音は 1 つの音源のトラックだけを借りる：`Interrupt::set_scope(マスク, 最初のトラック)` で、その音源のトラック（BGM の番号）のビットマスクと、音源全体のパラメータを書き戻すトラックを渡し、`set_param_info` にはその音源のパラメータを渡す。`Interrupt::render`・`start` には束（`&mut rack`）を渡す（[効果音の割り込み（ランタイム）](#効果音の割り込みランタイム)）。

## 効果音音源 sfx を鳴らす

`#synth sfx` の曲（[効果音音源 sfx（レトロ系）](07-sfx.md#効果音音源-sfxレトロ系)）は、`pikopiko-runtime` の `synth::sfx::SfxSynth`（`sfx` 機能、`no_std`・ヒープなし）で鳴らす。トラックごとに合成エンジンの音を 1 つ鳴らし、パン（`%pan`）と音量（`%vol`・`v`）をかけて混ぜる。

```rust
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::synth::sfx::SfxSynth;

static SE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/se.bin"));

let mut seq: Sequencer<'_, 2> = Sequencer::new(SE, 22_050).unwrap();
// 2 = 持てるトラックの数（状態の大きさが決まる）。チャンネルの数はバイナリのトラック数
let mut sfx: SfxSynth<2> = SfxSynth::new(22_050, usize::from(seq.header().tracks));
seq.render(&mut sfx, &mut buf);
```

- 状態の大きさは 1 トラックあたり約 4.6KB（前の音を 2ms で絞るため、合成エンジンの音を 2 つずつ持つ）。トラック 1 本で約 4.6KB、2 本で約 9.2KB、4 本で約 18KB、8 本で約 37KB（PC の 64 ビットで測った値）。RAM の小さいマイコンでは、使うトラックの数だけの `SfxSynth<N>` にする。
- 同じバイト列とサンプルレートなら、PC の `Player` で鳴らした音とサンプル単位で同じになる（PC の全体のリミッターが効かない大きさなら。効くほど大きい音は PC だけが下げる）。パンは PC のトラックのミキサーと同じ値の表（17 段）を使う。
- PC の `Player` はループで戻る直前の数ミリ秒（リミッターの先読みの分）を鳴らさずに捨て、シーク・効果音の割り込みの後はその分だけ遅れて鳴る。マイコンは遅れなく鳴らす。
- 鳴り終わる前に曲が終わった効果音（爆発など）は、余韻として最後まで鳴らしてから `Finished` になる（最長 10 秒）。
- PC で鳴らすときのトラックのミキサーの値（`comp`・`rev`・`fader`・`master` など）はバイナリでは使われない。`build` は W0122 で知らせる。マイコンでも効くパン・音量と合成エンジンのパラメータは知らせない。
- 効果音の割り込み（[効果音の割り込み（ランタイム）](#効果音の割り込みランタイム)）と、ほかの音源と組み合わせた曲（`Rack`、[音源を組み合わせた曲を鳴らす](#音源を組み合わせた曲を鳴らす)）でも使える。`set_param_info` には `sfx` のパラメータの既定値（PC の `pikopiko::synth::sfx::SFX`）を渡す。
- C の口（`pikopiko-runtime-ffi`）では、`sfx` 機能を入れて組み立て、`piko_rt_init` の `synth` に `PIKO_RT_SYNTH_SFX` を渡す（`PIKO_RT_SYNTH_AUTO` では選ばない）。入れると状態（`piko_rt_state_size`）は約 39KB（PC の 64 ビットで測った値。`sfx` のトラック 8 本分を含む）になるので、既定では入れない。

## 出力の EQ（ランタイム）

鳴らし終えた音に帯域の補正をかける（`libm` 機能）。曲は変えずに、実機の出力回路を模したり、機器のスピーカーに合わせたりする。中身は PC のミキサーの出力の EQ（[出力の EQ](03-playback.md#出力の-eq)）と同じで、バンドの種類と用意してある補正も同じ。

```rust
use pikopiko_runtime::output::{profile, EqSettings, OutputEq};

// 係数は前もって作る（三角関数を使うのはここだけ）
let mut eq = OutputEq::new(EqSettings::new(profile::FAMICOM, 22_050).unwrap());

// Sequencer が作った音の後ろに置く
seq.render(&mut ay, &mut buf);
eq.process_block(&mut buf);
```

- `no_std`・ヒープなし。`process`・`process_block` は掛け算と足し算だけで、オーディオの割り込みの中で呼べる。
- 計算は浮動小数点（`f32`）。FPU のないマイコン（`thumbv6m` など）でも動くが、1 バンドあたり 1 サンプルで掛け算 5 回・足し算 4 回を左右分するので、サンプルレートとバンドの数を控えめにする。
- 係数は機種をまたいで同じ値になる（`libm` で計算する）。

## 大きさの目安

- 同じ音長が続く音符は1音1バイト（直前からの音程差が -16〜+15 のとき）。
- 音量や音色の変更、短い待ちも1バイト。
- 同じ並びの2回目以降は後方参照（3バイト前後）になる。
- 音量エンベロープを使うと、ヘッダーのエンベロープ表に定義が入る（1件あたり 3 バイト + 段の数。`値:フレーム数` の段は 16 フレームごとに1バイト）。選ぶ命令 `@env 名前` は2バイト。
- 形式は 1 つだけで、ヘッダーの表（エンベロープ・ビブラート・デチューン・アルペジオ）は使っていなくても件数 0 の 1 バイトずつが入る。7 連符・9 連符、小数のテンポ、tick の音長 `%n` も同じ形式で書ける。加速・減速（`t140,2`）は 32 分音符ごとのテンポの命令になるので、1 回の加速・減速で 3〜4 バイト × 区切りの数だけ大きくなる。
- ヘッダーは 10 バイト前後（表の件数の 1 バイト × 4 を含む）、トラックごとに長さが 1〜2 バイト。

## 効果音の割り込み（ランタイム）

ランタイム層の `pikopiko_runtime::interrupt::Interrupt` で、`Player` と同じ割り込みができる（`no_std`・ヒープなし）。BGM と効果音はどちらもイベント列バイナリ（このページの初め）。マーカーへの移動と通知は、BGM の `Sequencer` で行う（[ランタイムで鳴らす](#ランタイムで鳴らす)）。BGM がループやシークで戻っても、鳴っている効果音は止まらない。BGM を一時停止（`set_paused`）すると効果音も止まる。

```rust
use pikopiko_runtime::synth::ay::{AySynth, AyConfig};
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::interrupt::{Interrupt, SfxChannels};

let mut ay = AySynth::new(AyConfig::ay(), 22_050, 3);
let mut bgm: Sequencer<'_, 3> = Sequencer::new(BGM, 22_050).unwrap();
let mut coin: Sequencer<'_, 1> = Sequencer::new(COIN, 22_050).unwrap();
let mut ints = Interrupt::<3, 8>::new(); // 3 チャンネル、パラメータを 8 個まで覚える
// AY のパラメータの既定値と音源全体か（PC の SynthSpec と同じ。番号は %env=0, %env_shape=1, …）
ints.set_param_info(0, 0, false); // env
ints.set_param_info(1, 0, true);  // env_shape
ints.set_param_info(2, 1024, true); // env_period
ints.set_param_info(3, 0, true);  // noise
ints.set_default_tone(0);

// 効果音を鳴らすとき（枠 0、C を借りる、優先度 1、効果音の既定の音色 0）
ints.start(&mut ay, 0, 1, SfxChannels::AUTO, 1, 0).unwrap();
coin.restart();

// 音声出力の割り込みなどで（効果音が終わると枠 0 を止めて C を返す）
let mut buf = [[0.0f32; 2]; 64];
ints.render(&mut ay, &mut bgm, &mut [&mut coin], &mut buf);
```

- `Interrupt::<CH, K>`：`CH` はチャンネル数の上限、`K` はチャンネルごとに覚えるパラメータの数（AY なら 8 で足りる）。
- `ints.start` の戻り値は、取り替えた（止めた）効果音の枠のビット。`ints.stop(&mut synth, 枠)` で止めて返す。`ints.is_active(枠)` で鳴っているか。
- 同じバイト列とサンプルレートなら、`Player` で `register_sfx` して鳴らしたときとサンプル単位で同じ音になる。

## 圧電ブザーを鳴らす

`pikopiko-runtime` の `synth::buzzer`（`buzzer` 機能、`no_std`・ヒープなし）を使う。イベント列バイナリ（このページの初め）を低いレート（例：1kHz、1 フレーム = 1 ミリ秒）の `Sequencer` で進め、出力が変わったときだけ PWM を設定し直す。

```rust
use pikopiko_runtime::synth::buzzer::{BuzzerSynth, BuzzerConfig};
use pikopiko_runtime::binary::Sequencer;

const RATE: u32 = 1_000; // 1 ミリ秒ごとのタイマーで進める
let mut synth = BuzzerSynth::new(BuzzerConfig::new().with_slot_ms(20), RATE, 2); // #synth buzzer slot=20、2 トラック
let mut seq: Sequencer<'_, 2> = Sequencer::new(SONG, RATE).unwrap();

// 1 ミリ秒ごとのタイマー割り込みで
if seq.step(&mut synth) {
    synth.tick(u32::MAX); // 切り替えを 1 フレーム進める
}
if synth.take_changed() {
    match synth.output() {
        Some(t) => pwm_set(t.freq_hz(), t.duty.permille()), // 周波数（Hz）とデューティ比（千分率）
        None => pwm_off(),
    }
}
```

- 効果音の割り込みを使うときは、`ints.render(&mut synth, &mut bgm, &mut [&mut fx], &mut [[0.0; 2]; 1])` で 1 フレームずつ進める（`Synth::next` が切り替えを進める。返る波形は使わなくてよい）。その後は上と同じく `take_changed` と `output` で PWM に反映する。
- `output()` の `Tone` は、周波数（`freq_mhz` は 1/1000 Hz、`freq_hz()` は四捨五入した Hz）・音色（`Duty`）・鳴らしているチャンネル・音量（`velocity`）を持つ。
- 発音の時刻は 1 ミリ秒単位に丸まる（PC で鳴らした音とのずれは最大 1 ミリ秒）。テンポの誤差はたまらない。
