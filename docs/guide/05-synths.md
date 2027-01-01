# 音源

## 内蔵音源と音源の選び方

曲の先頭の `#synth` で、鳴らす音源を選ぶ。何も書かなければ `basic`。音源は音を作るソフト音源のことで、Rust の API では音源の共通の口を `Synth` トレイト、その説明を `SynthSpec`（`pikopiko::synth`）と呼ぶ。

| 音源 | 内容 |
| --- | --- |
| `basic` | 標準。トラック26本まで、どのトラックでも6音色。`basic` 機能（既定で入る） |
| `ay-3-8912` | AY-3-8910/8912（ZX Spectrum 128、Amstrad CPC、MSX など）。3チャンネル、共有ノイズ、ハードウェアエンベロープ。`pikopiko` の `ay` 機能（既定で入る） |
| `ym2149` | YM2149（Atari ST など）。AY互換で、エンベロープが32段階。`ay` 機能（既定で入る） |
| `buzzer` | 圧電ブザー（DAC のないマイコン向け）。同時に 1 音で、トラックを短い間隔で切り替えて混ぜる（[圧電ブザー（buzzer）](#圧電ブザーbuzzer)）。`buzzer` 機能（既定で入る） |
| `sn76489` | TI SN76489（マスターシステム・メガドライブ・ゲームギア・BBC Micro）。矩形波 3 ＋ノイズ 1、10 ビットの分周、2dB 刻みの減衰（[SN76489](#sn76489)）。`pikopiko` の `sn76489` 機能か、CLI・MCP の `sn76489` 機能（既定で入る）で使える |
| `2a03` | ファミコン / NES の APU（Ricoh 2A03。DPCM なし）。パルス 2・三角波 1・ノイズ 1、スイープ（[2A03](#2a03)）。別名 `apu`・`nes`・`famicom`。`pikopiko` の `apu2a03` 機能か、CLI・MCP の `apu2a03` 機能（既定で入る）で使える |
| `scc` | コナミ SCC（MSX のカートリッジ）。5 チャンネルの波形メモリ音源で、波形を `@wave` で作れる（[SCC](#scc)）。`pikopiko` の `scc` 機能か、CLI・MCP の `scc` 機能（既定で入る）で使える |
| `dmg` | ゲームボーイ（DMG）の APU。パルス 2（A はスイープつき）・波形メモリ 1・ノイズ 1（[ゲームボーイ（dmg）](#ゲームボーイdmg)）。別名 `gameboy`・`gb`。`pikopiko` の `dmg` 機能か、CLI・MCP の `dmg` 機能（既定で入る）で使える |
| `fm4` | 16 ビット機向けの 4 オペレーター FM 音源（架空のチップ）。FM 6 チャンネル、FM 音源の一般的な 8 つのアルゴリズムとエンベロープ、内蔵の音色 8 つ（[FM4](#fm4)）。`pikopiko` の `fm4` 機能か、CLI・MCP の `fm4` 機能（既定で入る）で使える |
| `pcm` | 録音を鳴らす 8 ビットの PCM 音源。4 チャンネル、`#sample` の録音を `@0`〜`@7` で選び、鍵盤の高さで再生の速さを変える（[PCM](#pcm)）。`pikopiko` の `pcm` 機能か、CLI・MCP の `pcm` 機能（既定で入る）で使える |
| `va` | 拡張音源（任意）。バーチャルアナログ（アナログシンセを模した）のシンセ音源。トランスなどのシンセ音楽向け。`pikopiko` の `va` 機能か、CLI・MCP の `va` 機能（既定で入る）で使える（[拡張音源 va（バーチャルアナログ）](06-va.md)） |
| `sfx` | 効果音音源（任意）。レトロ系（8bit 風）の効果音を sfxr 系のパラメータで 1 回鳴らす。`pikopiko` の `sfx` 機能か、CLI・MCP の `sfx` 機能（既定で入る）で使える（[効果音音源 sfx（レトロ系）](07-sfx.md#効果音音源-sfxレトロ系)） |
| `sfx-hd` | 効果音音源（任意）。現代系の効果音を 4 つの層を重ねたパッチで 1 回鳴らす。`pikopiko` の `sfx-hd` 機能か、CLI・MCP の `sfx-hd` 機能（既定で入る）で使える（[効果音音源 sfx-hd（現代系）](07-sfx.md#効果音音源-sfx-hd現代系)） |

音源ごとの音色、パラメータ、オプションの詳細は [spec.md の8章](../spec.md#8-音源)、または `pikopiko synths` で確かめられる。

チップ音源（`basic`・`ay-3-8912`・`ym2149`・`buzzer`・`sn76489`・`2a03`・`scc`・`dmg`）は、矩形波や波形メモリの段差を帯域制限して鳴らす（高い音で、実機の出力にはない折り返しのざらつきが出ないように。出る音は 1 サンプル遅れる）。三角波の細かい段とノイズはそのまま。昔のエミュレーターのような荒い音にしたいときは、どのトラックでもよいので `%alias=1`（音源全体に効く）を書く。`sfx` も同じ `%alias` を持つ（発振器を 4 倍の細かさで計算して平均するのをやめる）。

`basic` だけで作った曲の見本は `crates/pikopiko/songs/basic/demo_hard_bounce.mml`（155 BPM、32 小節の 8bit のハードバウンス）。三角波の音程を急に落とすキック、ノイズのクラップとハイハット、アルペジオ、ポルタメントとデチューンのライザーを使っている。同じ曲を `va` で作り直した版と、音色だけを `va` に替えた版は [拡張音源 va](06-va.md) のデモ曲の一覧にある。

### ライブラリから使う

`#synth` を書いた曲は、`Player::new()` と `render_to_vec()` が自動でその音源を使う。呼び出し側のコードは `basic` のときと同じでよい。

```rust
let song = pikopiko::compile("#synth ay\nA t150 o5 l8 cdefgab>c")?;
assert_eq!(song.primary_synth().name, "ay-3-8912");          // 別名は正式名に直る
assert_eq!(song.primary_synth().get("clock"), Some("1773400")); // 省いたオプションは既定値で埋まる
let mut player = pikopiko::Player::new(std::sync::Arc::new(song), 48_000);
```

### 音色集（`#include "@basic/…"`・`#include "@ay/…"`・`#include "@buzzer/…"`）

`basic`・AY / YM・`buzzer` には、チップチューンでよく使う音色をまとめた**音色集**がある。`#include "@basic/<種類>"`（AY / YM は `@ay/<種類>`）を曲の先頭に書くと、その種類の音色の定義（マクロと `@env`・`@vib`・`@arp`・`@detune`）が読み込まれ、トラックで `$名前` と呼べる。

```text
#include "@basic/lead"
#include "@basic/bass"
#include "@basic/drums"
A t150 $pulse_lead v12 o5 l8 c d e g a4 g4
B $tri_bass v15 o2 l8 [c c >c< c]2
C $tri_kick v15 o1 l4 [a]4
D $noise_hat v9 o1 l8 [a]8
```

| 音源 | 読み込む名前 | 音色 |
| --- | --- | --- |
| `basic` | `@basic/lead` | `pulse_lead`（25% の矩形波、遅れてかかるビブラート）、`thin_lead`（12.5% の細い矩形波）、`square_lead`（50% の矩形波） |
| `basic` | `@basic/pluck` | `pulse_pluck`、`echo_pluck`（尾を少し長く引く）、`tri_pluck`（三角波） |
| `basic` | `@basic/bell` | `chip_bell`、`tri_bell`（三角波、出だしだけ 1 オクターブ上）、`soft_bell`（やわらかい） |
| `basic` | `@basic/bass` | `tri_bass`（三角波）、`pulse_bass`（矩形波）、`thin_bass`（25% の細い音） |
| `basic` | `@basic/strings` | `pulse_strings`（ゆっくり立ち上がる）、`solo_strings`（深いビブラート）、`tremolo_strings`（トレモロ） |
| `basic` | `@basic/brass` | `pulse_brass`（下から入る）、`fall_brass`（離すと落ちる）、`swell_brass`（ふくらむ） |
| `basic` | `@basic/guitar` | `pulse_guitar`（遅れてかかるビブラート）、`power_guitar`（パワーコード）、`mute_guitar`（ブリッジミュート） |
| `basic` | `@basic/perc` | `tri_timpani`（ティンパニ）、`steel_drum`（スチールドラム）、`cowbell`（カウベル） |
| `basic` | `@basic/fx` | `siren`（サイレン）、`riser`（ライザー）、`alarm`（アラーム） |
| `basic` | `@basic/kick` | `tri_kick`（三角波の高さを急に落とす）、`short_kick`（短く締まる）、`pulse_kick`（矩形波） |
| `basic` | `@basic/snare` | `noise_snare`、`tone_snare`（胴鳴りつき）、`short_snare`（短く乾く） |
| `basic` | `@basic/hat` | `noise_hat`、`open_hat`（余韻を引く）、`tick_hat`（ごく短い） |
| `basic` | `@basic/crash` | `noise_crash`（離した後も響く）、`long_crash`（さらに長い）、`splash`（短め） |
| `basic` | `@basic/tom` | `tri_tom`、`low_tom`（低く長い）、`pulse_tom`（矩形波） |
| `basic` | `@basic/drums` | `@basic/kick`・`snare`・`hat`・`crash`・`tom` の全部 |
| `basic` | `@basic/all` | `basic` の全部 |
| AY / YM | `@ay/lead` | `ay_lead`、`ay_swell_lead`（ゆっくり立ち上がる）、`ay_square_lead`（ときどきオクターブ上が混ざる） |
| AY / YM | `@ay/pluck` | `ay_pluck`、`ay_octave_pluck`（出だしだけ 1 オクターブ上）、`ay_stab_pluck`（すぐ切れる） |
| AY / YM | `@ay/bell` | `ay_bell`、`ay_short_bell`（短く消える）、`ay_chime`（短いチャイム） |
| AY / YM | `@ay/bass` | `ay_bass`、`ay_pluck_bass`、`ay_thin_bass`（1 オクターブ上の細い音） |
| AY / YM | `@ay/strings` | `ay_strings`（ゆっくり立ち上がる）、`ay_solo_strings`（深いビブラート）、`ay_tremolo_strings`（トレモロ） |
| AY / YM | `@ay/brass` | `ay_brass`（下から入る）、`ay_fall_brass`（離すと落ちる）、`ay_swell_brass`（ふくらむ） |
| AY / YM | `@ay/guitar` | `ay_guitar`（遅れてかかるビブラート）、`ay_power_guitar`（パワーコード）、`ay_mute_guitar`（ブリッジミュート） |
| AY / YM | `@ay/perc` | `ay_timpani`（ティンパニ）、`ay_steel_drum`（スチールドラム）、`ay_cowbell`（カウベル） |
| AY / YM | `@ay/fx` | `ay_siren`（サイレン）、`ay_riser`（ライザー）、`ay_alarm`（アラーム） |
| AY / YM | `@ay/kick` | `ay_kick`、`ay_short_kick`（短く締まる）、`ay_noise_kick`（ノイズ入り） |
| AY / YM | `@ay/snare` | `ay_snare`（矩形波とノイズ）、`ay_short_snare`（短く乾く）、`ay_tone_snare`（胴鳴り強め） |
| AY / YM | `@ay/hat` | `ay_hat`、`ay_open_hat`（余韻を引く）、`ay_tick_hat`（ごく短い） |
| AY / YM | `@ay/crash` | `ay_crash`（離した後も響く）、`ay_long_crash`（さらに長い）、`ay_splash`（短め） |
| AY / YM | `@ay/tom` | `ay_tom`、`ay_low_tom`（低く長い）、`ay_noise_tom`（ノイズ入り） |
| AY / YM | `@ay/drums` | `@ay/kick`・`snare`・`hat`・`crash`・`tom` の全部 |
| AY / YM | `@ay/all` | AY / YM の全部 |
| `buzzer` | `@buzzer/lead` | `buzz_lead`（50% の矩形波、遅れてかかるビブラート）、`buzz_thin_lead`（12.5% の細いパルス波）、`buzz_octave_lead`（数フレームごとにオクターブ上へ跳ぶ） |
| `buzzer` | `@buzzer/bass` | `buzz_bass`（50% の矩形波）、`buzz_pulse_bass`（25% のパルス波）、`buzz_walk_bass`（オクターブ上へ跳ぶ） |
| `buzzer` | `@buzzer/fx` | `buzz_siren`（50% の矩形波のサイレン）、`buzz_riser`（2 オクターブ下から上がる）、`buzz_alarm`（2 つの高さを交互に鳴らす） |
| `buzzer` | `@buzzer/all` | `buzzer` の全部 |

- `buzzer` は音量が変わらず、ノイズも出せないので、持つのは単音の `lead`・`bass`・`fx` だけ。音色は波形（デューティ比）・ビブラート・アルペジオで作り、`@env` は書かない。 一覧や補完では短い別名の `@beep/lead` の形でも出る（どちらでも読める）。
- 音色は波形（`@n`）と `@env`・`@vib`・`@arp`・`@detune` を全部決める（使わないものは `off`）。音色を切り替えても、前の音色の効果が残らない。
- 音量（`v`）は決めない。この 2 つの音源には `%gain` がないので、音量は曲の `v` で決める。
- AY / YM のノイズの高さは音源全体の `%noise`（1 つのノイズを全チャンネルで共有する）なので、音色では決めない。`@ay/…` は YM2149 の曲でも使える。
- どの音源も単音なので、和音で鳴らす種類（パッド・和音・鍵盤）はない。
- `fm4`・`sn76489`・`2a03`・`scc`・`dmg` の音色集は、それぞれの音源の節に書く。
- 一覧は `pikopiko library`（`--json`）と MCP の `list_synths`（`library`）・`get_tones`、ライブラリからは `pikopiko::composer::library::tones(&pikopiko::synth::BASIC)`。
- 音色を測る道具（`pikopiko tone`・MCP の `measure_tone`）でも測れる。音色の前に `@env` などの定義の行を置け、音色集の音色は `$pulse_pluck` のように名前だけでよい（YM2149 の曲でも `$ay_lead` だけで `@ay/…` を読み込む）。この 2 つの音源には `%gain` がないので、音量・最大値・帯域の割合は目安と比べず、音量の直し方も出さない（[音色を数値で測る](06-va.md#音色を数値で測る)）。

### チップの音源でミキサーを使う（PC）

PC で鳴らすときは、チップの音源（`basic`・`ay-3-8912`・`ym2149`・`2a03`・`dmg`・`scc`・`sn76489`）でも、`va` と同じトラックのミキサーの値（`%fader`・`%comp`・`%rev` など）・曲の中のバス（`#bus`）・出口（`#out`）を書ける（文法仕様の 3.20）。

```text
#synth ay
#bus glue %comp=60
A t140 %bus=glue o4 l8 c e g e
B %bus=glue %mix.pan=4 %rev=25 o3 l4 c g
C @1 %dly=20 l16 [c r]4
```

- `%pan` は今までどおり音源のパン（実機の振り分け）。ミキサーのパンは `%mix.pan`（音源の一覧にも `mix.pan` で並ぶ）。
- ミキサーの値・バス・出口を書いた曲だけ、チャンネルごとの音がミキサーを通る。書かない曲の音は今までと同じ。
- バスは音源のチャンネルの数を超えて足せる（AY の 3 トラックに、バスを足せる。合計 32 まで）。
- リミッターは掛けない（今までと同じ）。ゲーム全体のミキサーで鳴らせば、そちらの最後で 1 回掛かる。
- マイコン向けのバイナリ（`build`）では、ミキサーの値とバスは使われず、音源の中で混ぜた音になる。

### 音源を組み合わせる（PC）

`#synth` にトラック名の範囲を書くと、1 曲で音源を 4 つまで組み合わせられる（文法仕様の 8 章）。FM 音源と PSG のような実機の組み合わせや、チップの音と `va` を 1 曲で鳴らすときに使う。

```text
#synth ay A-C
#synth va D
A t140 o5 l8 c e g e
D @1 o3 l2 c g
```

- 範囲の先頭の名前が、その音源のチャンネル 0（上の `D` は `va` の 1 本目）。`%`・`@` はトラックの音源のもので書く。
- 鳴らす側は何も変えなくてよい：`pikopiko::synth::player`・`Player::new`・`render` 系は、曲の音源を作って束ねる（`pikopiko::synth::create_for_song`。中身はランタイムの `pikopiko_runtime::rack::Rack`）。音源ごとの遅れ（`va` の先読みのリミッターなど）はそろえて鳴らす。
- 曲の情報は `Song::synths`（音源の一覧）と `Song::track_synths`（トラックごとの音源の番号）。音源が 1 つの曲は今までどおり 1 つで、`Song::primary_synth` で取り出せる。
- `#bus`・`#out` は音源をまたいで使える（PC で鳴らすとき）。たとえばチップのドラムと `va` のベースを同じバスのコンプに通せる。バスの値は先頭の `#synth` の音源で書く。番号のバス（`%bus=6`）は同じ音源のトラックへだけ送れる。
- 音源の音を足した後に、リミッターを 1 回だけかける。音量はトラックの `v` と `%mix.trim` で合わせる。
- VGM にはできない。効果音の割り込みは、束の中の 1 つの音源のトラックだけを借りる（PC の `Player`。[効果音の割り込み](03-playback.md#効果音の割り込み)）。マイコン向けのバイナリ（`build`）には書き出せる（鳴らし方は [マイコンで鳴らす](08-embedded.md#音源を組み合わせた曲を鳴らす)）。ただし、バス・出口を使う曲はバイナリにできない。

## AY-3-8912 / YM2149

### AY-3-8912 で書く

```text
#synth ay-3-8912 clock=1773400 pan=abc
A t150 @0 v13 o5 l8 [c e g >c<]2
B %env=1 %env_shape=10 %env_period=600 o3 c1
C @1 %noise=4 v10 l16 [c r r c]4
```

- トラックは3本まで。トラック A、B、C がチャンネル A、B、C になる。
- `@0` = 矩形波、`@1` = ノイズ、`@2` = 矩形波 + ノイズ。
- `%env=1` にしたトラックは、音量がハードウェアエンベロープになる（`v` は無視）。エンベロープの形と周期（`%env_shape`、`%env_period`）とノイズの周期（`%noise`）は**音源全体で1つ**なので、どのトラックから書いても全体が変わる。
- 音の高さはクロックを整数で割って作るので、実機と同じわずかな音程のずれが出る。出せない低さの音は警告 W0501 になる。
- `clock` は機種に合わせる（ZX Spectrum 128 = 1773400、MSX = 1789772、Amstrad CPC = 1000000、Atari ST の YM2149 = 2000000）。

### ステレオとミュート

- `pan=abc` なら A が左、B が中央、C が右に出る。`pan=mono`（既定）なら全チャンネルが中央。`pan` オプションは各チャンネルの最初の位置を決めるだけで、`%pan=0〜16`（0 = 左、8 = 中央、16 = 右）でトラックごとに変えられる。`%pan` は `basic` でも使える。
- 6通りの並びを名前で選ぶ必要はない。MML ではトラックを書く順にチャンネル A・B・C が決まるので、左に置きたいトラックを先に書けばよい。
- `%pan` は実機の AY にない拡張で、途中で変えるとプツッというノイズが出ることがある。デメリットと制限の一覧は [spec.md 8.4](../spec.md#84-パンpanとその制限)。
- レジスタを直接書いて鳴らすときは、`AySynth::set_pan(ch, 位置)` でパン位置を変える（レジスタとは別に持つ）。
- `Command::SetMute` と `Command::SetSolo` はチャンネル単位で効く。ミュートしてもノイズやエンベロープなどの共有部分は進み続けるので、ほかのチャンネルの音は変わらない。

### AY をレジスタで直接操作する

AY の実体は `pikopiko-runtime` クレートの `synth::ay::AySynth`（`ay` 機能）で、内部の状態をレジスタ R0〜R15 として持つ。MML の音符はレジスタへの書き込みとして表され、ZX Spectrum などの既存データのように、レジスタを直接書いて鳴らすこともできる。

```rust
use pikopiko_runtime::synth::ay::{AySynth, AyConfig};
use pikopiko_runtime::Synth;

let mut ay = AySynth::new(AyConfig::ay(), 44_100, 3);  // 1,773,400 Hz、モノラル
ay.write_register(0, 252);   // チャンネル A の周期（下位）
ay.write_register(1, 0);     // チャンネル A の周期（上位4ビット）
ay.write_register(8, 15);    // チャンネル A の音量 15
let frame = ay.next(0b111);  // 1フレーム
```

- R13 に書くと、実機と同じくエンベロープが頭から始まる。R14・R15（I/O ポート）は値を保持するだけ。
- `AyConfig::ay()`（YM2149 は `AyConfig::ym()`）に `with_clock_hz`・`with_pan` をつないでクロックとステレオ配置を決める。既定のクロックは `pikopiko_runtime::synth::ay::DEFAULT_CLOCK_HZ`（1,773,400 Hz）。

## FM4

16 ビットの 2D ゲーム向けの FM 音源（架空のチップ）。FM 6 チャンネル（トラック A〜F）で、1 チャンネルは 4 つのオペレーター。パラメータの並び・8 つのアルゴリズム・エンベロープは FM 音源の一般的な形（OPN 系）にそろえてある。PSG は持たないので、実機のような構成にするときは範囲つきの `#synth` で組み合わせる（[音源を組み合わせる](#音源を組み合わせるpc)）。

```text
#synth fm4 A-F
#synth sn76489 G-J
A t140 @2 o2 l8 [c c >c< c]4
B @1 o4 l4 [e g >c< g]2
G v9 o6 l16 [c e g >c<]8
```

- 内蔵の音色は `@0` サイン波・`@1` エレクトリックピアノ・`@2` ベース・`@3` ブラス・`@4` ベル・`@5` オルガン・`@6` ストリングス・`@7` リード。
- 音量 `v`（0〜15）はキャリアの大きさだけを変える（1 段 3dB、`v0` は無音）。
- 音程は 11 ビットの F ナンバーと 3 ビットのブロックで量子化する（クロックは `clock=`、既定 8000000）。
- パラメータ：`%pan`（0〜16）、`%lfo`（音源全体の LFO の速さ。0 = 止める、1〜8 = 約 4〜72Hz）、`%ams`（音量の揺れの深さ 0〜3。音色の AM が 1 のオペレーターだけ揺れる）、`%pms`（音程の揺れの深さ 0〜7、最大 80 セント）、`%bits`（音源全体の出力の分解能 9〜14 ビット。9 で実機の DAC のような粗さ）。PC ではほかのチップの音源と同じく、トラックのミキサーの値（`%fader` など）も書ける。
- 実体は `pikopiko-runtime` の `synth::fm4::Fm4Synth`（`fm4` 機能、`no_std`・ヒープなし、整数だけで計算）。`load_patch` で好きな音色（`Patch`：アルゴリズム・帰還・4 つのオペレーターの AR・DR・SR・RR・SL・TL・KS・ML・DT・AM）を入れられる。
- 自分の音色は `@fm 名前 = …` で作り、トラックで `@fm 名前` と書いて使う。値はアルゴリズム・フィードバックと、4 つのオペレーターの `AR DR SR RR SL TL KS ML DT AM`（全部で 42 個。`/` は区切りで、なくてもよい）。

```text
#synth fm4
@fm bell = 4 5 / 31 10 0 7 4 30 0 2 3 0 / 31 12 2 6 5 0 0 1 3 0 / 31 10 0 7 4 30 0 7 3 0 / 31 14 3 6 6 0 0 1 3 0
A t120 @fm bell o5 l8 c e g >c
```

- LFO の例：`A %lfo=5 %pms=4 @6 o4 c1`（ストリングスに軽いビブラート。はっきり揺らすなら `%pms=6`）。`%lfo` は音源全体の値なので、どのトラックで書いても全部のチャンネルに効く。
- SSG-EG：`%ssg1`〜`%ssg4`（オペレーター 1〜4、0〜15）。8〜15 で効き、エンベロープが約 48dB 下がるたびに形をくり返す（8 くり返し・9 下がって止まる・10 往復・11 下がって大きいまま止まる・12 逆向きのくり返し・13 上がって大きいまま止まる・14 逆向きの往復・15 上がって無音で止まる）。0〜7 は使わない。下がり続ける音色（SL が大きく DR・SR が速い）のキャリアに掛けると、音の大きさが速く揺れる。例：`A @4 %ssg4=10 %ssg2=10 o5 c1`。
- オペレーターごとの音程のずれ：`%sd1`〜`%sd4`（セント。2400 = ずらさない、1200 = 1 オクターブ下、3600 = 1 オクターブ上）。FM 音源の「3 チャンネル目の特殊モード」の代わりで、どのトラックでも使える。キャリアをわずかにずらすと厚みが出て（`%sd2=2407`）、モジュレーターを半端な高さにすると金属的な音になる。
- 音色集：`#include "@fm4/bass"` のように読み、`$fm4_bass` で呼ぶ（`@fm4/drums` はドラム、`@fm4/all` は全部）。内蔵の `@1`〜`@7` は同じ名前の音色と同じ値なので、`@fm` の値の手本にもなる。

| ファイル | 音色 |
| --- | --- |
| `@fm4/lead` | `fm4_lead`・`fm4_square_lead`・`fm4_organ` |
| `@fm4/pluck` | `fm4_epiano`・`fm4_clav`・`fm4_harp` |
| `@fm4/bell` | `fm4_bell`・`fm4_glock`・`fm4_tubular` |
| `@fm4/bass` | `fm4_bass`・`fm4_sub_bass`・`fm4_slap_bass` |
| `@fm4/brass` | `fm4_brass`・`fm4_syn_brass`・`fm4_horn` |
| `@fm4/strings` | `fm4_strings`・`fm4_slow_strings`・`fm4_solo_strings` |
| `@fm4/guitar` | `fm4_guitar`・`fm4_clean_guitar`・`fm4_mute_guitar` |
| `@fm4/perc` | `fm4_timpani`・`fm4_marimba`・`fm4_cowbell` |
| `@fm4/fx` | `fm4_siren`・`fm4_riser`・`fm4_laser` |
| `@fm4/kick` | `fm4_kick`・`fm4_short_kick`・`fm4_punch_kick` |
| `@fm4/snare` | `fm4_snare`・`fm4_short_snare`・`fm4_low_snare` |
| `@fm4/hat` | `fm4_hat`・`fm4_open_hat`・`fm4_tick_hat` |
| `@fm4/crash` | `fm4_crash`・`fm4_ride`・`fm4_splash` |
| `@fm4/tom` | `fm4_tom`・`fm4_low_tom`・`fm4_drop_tom` |

```text
#synth fm4
#include "@fm4/all"
A t140 $fm4_bass o2 l8 [c c >c< c]4
B $fm4_epiano o4 l4 [e g >c< g]2
C $fm4_kick o1 l4 [a $fm4_snare a $fm4_kick]4
```

- 続けて弾いた音（前の音のリリースの途中）は、波形を続きから鳴らし、大きさも飛ばさずに最速で近づける（プチノイズを防ぐ）。止まった状態から弾いた音は毎回同じ立ち上がり。
- 組み合わせた曲の見本は `crates/pikopiko/songs/fm4/demo_16bit_stage.mml`（140 BPM、32 小節、約 55 秒。`fm4` のベース・リード・和音・ブラス、`sn76489` のアルペジオと対旋律、`pcm` の組み込みのドラムキット）。音量は `v` で、3 つの音源がほぼ同じ大きさに聞こえ、重なっても音割れしないように合わせてある。
- 帰還 7 は雑音が多く、音割れのように聞こえる。曲に書いた `@fm` の帰還が 7 なら警告 W0123（音色集のスネアのように、わざと雑音にするときは無視してよい）。音源を組み合わせて音量を上げた曲は、`pikopiko check --peak` で音割れも調べられる（W0124）。

## PCM

録音（WAV）を 8 ビットにして鳴らす音源。4 チャンネル（トラック A〜D）。16 ビット機のドラム（ハイハット・音程の下がるキック・スネア）のように、FM や PSG では作りにくい音を録音で足す。マイコンでも同じ音で鳴る（整数で鳴らし、ヒープを使わない）。

```text
#synth fm4 A-F
#synth pcm G-H
#sample 0 "@pcm/kick"
#sample 1 "@pcm/snare"
#sample 2 "@pcm/hat"
A t140 @2 o2 l8 [c c >c< c]4
G @0 l4 [c @1 c @0 c @1 c]4
H @2 l8 [c c c c c c c c]4
```

- 組み込みのドラムキット：WAV がなくても `#sample 0 "@pcm/kick"` のように書けば鳴る。`kick`（キック）・`snare`（スネア）・`hat`（クローズのハイハット）・`open_hat`（オープンのハイハット）・`clap`（クラップ）・`tom`（タム。高さを変えて鳴らし分ける）・`crash`（クラッシュ）・`rim`（リム）の 8 つ。合成して作った音で、利用者の WAV と同じように変換・バイナリへの埋め込みをする。
- 自分の録音は `#sample スロット "パス" [元の高さ]` で読み、`@0`〜`@7` でスロット 0〜7 を選ぶ。`#sample` のないスロットを選ぶと鳴らない（警告 W0115）。
- 録音は音源を作るときに、モノラル・直流なし・`rate=` の速さ（既定 16000Hz、8000〜32000）・8 ビットに変換する。1 つの録音は 65535 サンプル（16kHz で約 4 秒）までで、超えた分は切り捨てる。
- `#synth pcm format=adpcm` で、録音を 4 ビットの ADPCM（IMA 方式）で持つ（既定は `format=pcm8`）。録音の表はほぼ半分の大きさになり（16kHz で 1 秒 8KB）、マイコンのフラッシュを節約できる。戻した音は 16 ビットの精度で、8 ビットの PCM より細かい音量は出るが、高い音（ハイハットなど）は 4 ビットの刻みの分だけ少し濁る。鳴らす間の計算も整数だけで、`Player` とイベント列バイナリは同じ音。
- 鍵盤の高さで再生の速さを変える（元の高さ（既定 `o4 c`）で元の速さ、1 オクターブ上で 2 倍）。ドラムは元の高さで鳴らせば録音どおり。
- 音量 `v`（0〜15）は 1 段 2dB、`v0` は無音。
- ループ：`#sample 0 "pad.wav" 60 loop=4410,8820` のように元の WAV のサンプルの位置でループ点を書くと、押している間ループの中を繰り返す（`loop=4410` は終わりまで、`loop=off` はループしない）。書かなければ、WAV に書き込まれたループ（`smpl` チャンク）を使う。離すと `%release`（ミリ秒）の長さで下げて止める。
- パラメータ：`%pan`（0〜16）、`%oneshot`（1 = 最後まで鳴らす（既定、ドラム向け）、0 = 音を離したら止める）、`%interp`（0 = サンプルの間を補わない（既定、8 ビットらしい粗さ）、1 = 直線で補う）、`%release`（離したときに下げる長さ、ミリ秒、0〜2000。0 は約 1ms。ループする録音と `%oneshot=0` に効く）。止めるときと、同じチャンネルで弾き直すときは、前の音を約 1ms で下げる（プチノイズを防ぐ）。
- 実体は `pikopiko-runtime` の `synth::pcm::PcmSynth`（`pcm` 機能、`no_std`・ヒープなし）。録音の表（バイト列）を借りて鳴らす。表は本体の `pikopiko::synth::pcm::bank_for`（曲の `#synth pcm` の設定から）か `encode_bank` で作れる。
- `pikopiko build` で作るイベント列バイナリ（マイコン向け）には録音が入る。マイコンでは `Sequencer::pcm_bank_of(音源の番号)`（`pcm` が 1 つなら `pcm_bank()`）で取り出した録音の表を `PcmSynth::new` に貸して鳴らす（コピーしない）。録音の表は `pcm` の音源ごとに 1 つで、それぞれ 1MB まで。効果音は BGM の録音の表で鳴る。
- `pcm` を 2 つ組み合わせるときは、`#sample 0 "kick.wav" on=G` のように、録音を渡す音源をそのトラックで指す（`on=` がなければ全部の音源に渡る）。

### 音色集（`#include "@pcm/…"`）

`#include "@pcm/<種類>"` で、組み込みのドラムキットの録音と、それを鳴らす音色を読み込み、`$名前` で呼ぶ。音色集のファイルは録音を `#sample` で読むので、曲に `#sample` を書かなくてよい。

- スロットはキットの順に決まっている（`kick` 0・`snare` 1・`hat` 2・`open_hat` 3・`clap` 4・`tom` 5・`crash` 6・`rim` 7）。どのファイルも同じスロットに同じ録音を読むので、いくつ読んでもぶつからない。
- 曲の本文に同じスロットの `#sample` を書くと、書いた順によらず本文の録音を使う（`#sample 0 "mykick.wav" 33` で `$pcm_kick` を自分の録音で鳴らせる）。
- 録音の元の高さは `o1 a`（33）。`o1 a` で鳴らせば録音どおりの速さ（ほかの音源のドラムの音色集と同じ高さ）。
- 録音は 8 つのドラムだけなので、旋律の種類は持たない。音程のある打楽器（`perc`）は録音の高さを落として響きを伸ばしたもの。

| 読み込む名前 | トラック | 音色 |
| --- | --- | --- |
| `@pcm/kick` | A〜D | `pcm_kick`・`pcm_tight_kick`・`pcm_low_kick` |
| `@pcm/snare` | A〜D | `pcm_snare`・`pcm_high_snare`・`pcm_clap`・`pcm_rim` |
| `@pcm/hat` | A〜D | `pcm_hat`・`pcm_open_hat`・`pcm_pedal_hat` |
| `@pcm/crash` | A〜D | `pcm_crash`・`pcm_splash`・`pcm_dark_crash` |
| `@pcm/tom` | A〜D | `pcm_tom`・`pcm_high_tom`・`pcm_low_tom` |
| `@pcm/perc` | A〜D | `pcm_timpani`・`pcm_gong`・`pcm_metal` |
| `@pcm/drums` | | ドラム（kick・snare・hat・crash・tom）の全部 |
| `@pcm/all` | | 全部 |

```text
#synth fm4 A-F
#synth pcm G-H
#include "@pcm/drums"
A t140 @2 o2 l8 [c c >c< c]4
G o1 l4 [$pcm_kick a $pcm_snare a $pcm_kick a $pcm_clap a]4
H o1 l8 [$pcm_hat a a a $pcm_open_hat a]8
```

## SN76489

マスターシステム・メガドライブ・ゲームギア・BBC Micro などの PSG。矩形波 3 チャンネル（トラック A〜C）とノイズ 1 チャンネル（トラック D）を持つ。実機と同じ制約を、そのまま試せる。

```text
#synth sn76489
A t140 o4 l8 [c e g >c<]4
D t140 %noise_mode=0 %noise_rate=1 l8 [c r c c]4
```

- 4 つ目のトラック（D）は常にノイズで、音の高さを持たない（音符は音量とリズムだけが効く）。ノイズの種類は `%noise_mode`（0 = 周期的ノイズ、1 = 白色ノイズ）、速さは `%noise_rate`（0〜2 = クロック ÷ 512・1024・2048、3 = トラック C の音の高さに連動）。どちらも書くとノイズのシフトレジスタが初期値に戻る。
- 音程は 10 ビットの分周値（1〜1023）で決まるので、高い音ほど刻みが粗い。低い音（約 110Hz より下）は出せず、音域の外は診断になる。
- 音量は 2dB 刻みの 4 ビットの減衰。`v15` が最大、`v0` が消音。
- クロックは `clock=` で変える（NTSC = 3579545（既定）、PAL = 3546893、BBC Micro = 4000000）。ゲームギアの左右の振り分けは、実機のレジスタの代わりに `%pan`（0〜16）で持つ。
- 実体は `pikopiko-runtime` の `synth::sn76489::Sn76489Synth`（`sn76489` 機能、`no_std`・ヒープなし）。`write_tone`・`write_attenuation`・`write_noise` で、レジスタ相当の値を直接書いて鳴らせる。

### 音色集（`#include "@psg/…"`）

`#include "@psg/<種類>"` で音色を読み込み、`$名前` で呼ぶ。決まったトラックでしか出ない音色は、表のトラックで使う。

| 読み込む名前 | トラック | 音色 |
| --- | --- | --- |
| `@psg/lead` | A〜C | `psg_lead`・`psg_soft_lead`・`psg_echo_lead` |
| `@psg/pluck` | A〜C | `psg_pluck`・`psg_fifth_pluck`・`psg_blip_pluck` |
| `@psg/bell` | A〜C | `psg_bell`・`psg_glass_bell`・`psg_chime` |
| `@psg/bass` | A〜C | `psg_bass`・`psg_pluck_bass`・`psg_slap_bass` |
| `@psg/strings` | A〜C | `psg_strings`・`psg_solo_strings`・`psg_tremolo_strings` |
| `@psg/brass` | A〜C | `psg_brass`・`psg_fall_brass`・`psg_swell_brass` |
| `@psg/guitar` | A〜C | `psg_guitar`・`psg_power_guitar`・`psg_mute_guitar` |
| `@psg/perc` | A〜C | `psg_timpani`・`psg_steel_drum`・`psg_cowbell` |
| `@psg/fx` | A〜C | `psg_siren`・`psg_riser`・`psg_alarm` |
| `@psg/kick` | D | `psg_kick`・`psg_short_kick`・`psg_noise_kick` |
| `@psg/snare` | D | `psg_snare`・`psg_short_snare`・`psg_low_snare` |
| `@psg/hat` | D | `psg_hat`・`psg_open_hat`・`psg_tick_hat` |
| `@psg/crash` | D | `psg_crash`・`psg_dark_crash`・`psg_splash` |
| `@psg/tom` | A〜C | `psg_tom`・`psg_low_tom`・`psg_drop_tom` |
| `@psg/drums` | | ドラム（kick・snare・hat・crash・tom）の全部 |
| `@psg/all` | | 全部 |

```text
#synth sn76489
#include "@psg/all"
A t140 $psg_lead v12 o5 l8 [c e g e]4
B $psg_bass v13 o3 l8 [c c g c]4
D $psg_kick v15 l8 [c $psg_hat c $psg_snare c $psg_hat c $psg_kick]4
```

- ドラムはトラック D のノイズで鳴らす（音の高さは効かない）。ドラムの音色はノイズの種類と速さ（`%noise_mode`・`%noise_rate`）も決めるので、続けて別のドラムを鳴らしても前の音色のノイズが残らない。
- o2a より低い音は出ないので、ベースは o3 前後で使う。
- 音色は波形と `@env`・`@vib`・`@arp`・`@detune` を全部決め、音量（`v`）は決めない（`basic`・AY / YM の音色集と同じ約束）。測る道具（`pikopiko tone`・MCP の `measure_tone`）で音色集の音色を名前だけ渡すと、表のトラックで鳴らして測る。自分で作った音色は `--track D`（MCP は `track`）でトラックを選ぶ。

## 2A03

ファミコン / NES の APU（Ricoh 2A03）。パルス 2 チャンネル（トラック A・B）、三角波 1 チャンネル（トラック C）、ノイズ 1 チャンネル（トラック D）。DPCM（サンプルの再生）は入れていない（サンプルは `basic` や `va` のドラムなど、ほかの音源を使う）。

```text
#synth 2a03
A t150 o4 l8 @2 [c e g >c<]4
B t150 o4 l8 @1 %sweep_shift=3 %sweep_period=1 %sweep_neg=1 [e g >c e<]4
C t150 o3 l4 [c g]4
D t150 %noise_mode=1 %noise_period=9 l8 [c r c c]4
```

- 音色番号 `@n` はパルスのデューティ（0 = 12.5%、1 = 25%、2 = 50%（既定）、3 = 75%）。三角波とノイズのトラックは音色を無視する。`@duty` を使うと、音ごとにデューティをフレーム単位で切り替えられる（ファミコンの定番）。
- パルスの音程は 11 ビットのタイマー（クロック ÷ 16 ÷ (タイマー + 1)）、三角波はその半分の周波数。タイマーが 8 未満のパルスは実機と同じく鳴らない。三角波は音量を変えられず、`v0` か `v1` 以上かの 2 段だけ。三角波は実機と同じく、音を止めると波の途中の高さで止まり、次の音はそこから続く（音の切れ目でプチッと鳴らない）。
- ノイズ（トラック D）は音の高さを持たない。`%noise_period`（0〜15、実機の周期の表の番号）で速さ、`%noise_mode`（0 = 長周期、1 = 短周期の金属的な音）で種類を決める。
- スイープ（`%sweep_shift`・`%sweep_period`・`%sweep_neg`）はパルスに効く。120Hz で動き、`%sweep_neg=0` は音程が下がる向き（実機の加算）、`1` は上がる向き。目標が範囲を超えると鳴り止む。**`dmg` とは 0・1 の向きが逆**（どちらも実機のレジスタのとおり）なので、ほかの音源やツールの MML を写すときは向きを確かめる。ビブラートやポルタメントで音の高さを動かしても、スイープで動いた分は保たれる。実機はスイープを使わない（`%sweep_shift=0`）ときも約 109Hz より低いパルスを鳴らさないが、ここでは鳴らす（低いパルスが黙って消えないように）。
- ミキサーは実機の非線形の式で混ぜる。音が重なるほど 1 音あたりの音量が少し下がり、三角波とノイズはパルスに比べて大きめに出る（DPCM のない実機と同じ釣り合い）。
- クロックは `clock=` で変える（NTSC = 1789773（既定）、PAL = 1662607）。左右の振り分けは実機にないので `%pan`（0〜16）で持つ。
- 実体は `pikopiko-runtime` の `synth::apu2a03::Apu2a03Synth`（`apu2a03` 機能、`no_std`・ヒープなし）。`write_timer`・`write_volume`・`write_duty`・`write_noise` でレジスタ相当の値を直接書ける。

### 音色集（`#include "@apu/…"`）

`#include "@apu/<種類>"` で音色を読み込み、`$名前` で呼ぶ。決まったトラックでしか出ない音色は、表のトラックで使う。

| 読み込む名前 | トラック | 音色 |
| --- | --- | --- |
| `@apu/lead` | A・B | `apu_lead`・`apu_soft_lead`・`apu_echo_lead` |
| `@apu/pluck` | A・B | `apu_pluck`・`apu_fifth_pluck`・`apu_blip_pluck` |
| `@apu/bell` | A・B | `apu_bell`・`apu_glass_bell`・`apu_chime` |
| `@apu/bass` | C | `apu_bass`・`apu_drop_bass`・`apu_short_bass` |
| `@apu/strings` | A・B | `apu_strings`・`apu_solo_strings`・`apu_tremolo_strings` |
| `@apu/brass` | A・B | `apu_brass`・`apu_fall_brass`・`apu_swell_brass` |
| `@apu/guitar` | A・B | `apu_guitar`・`apu_power_guitar`・`apu_mute_guitar` |
| `@apu/perc` | A・B | `apu_timpani`・`apu_steel_drum`・`apu_cowbell` |
| `@apu/fx` | A・B | `apu_siren`・`apu_riser`・`apu_alarm` |
| `@apu/kick` | C | `apu_kick`・`apu_short_kick`・`apu_long_kick` |
| `@apu/snare` | D | `apu_snare`・`apu_short_snare`・`apu_low_snare` |
| `@apu/hat` | D | `apu_hat`・`apu_open_hat`・`apu_tick_hat` |
| `@apu/crash` | D | `apu_crash`・`apu_dark_crash`・`apu_splash` |
| `@apu/tom` | C | `apu_tom`・`apu_low_tom`・`apu_drop_tom` |
| `@apu/drums` | | ドラム（kick・snare・hat・crash・tom）の全部 |
| `@apu/all` | | 全部 |

```text
#synth 2a03
#include "@apu/all"
A t150 $apu_lead v12 o5 l8 [c e g e]4
C $apu_bass v15 o2 l8 [c c g c]4
D $apu_hat v10 l8 [c c $apu_snare c $apu_hat c]4
```

- ベース・キック・タムはトラック C の三角波（音量は鳴るか止まるかだけなので、音の長さで形を作る）、スネア・ハイハット・クラッシュはトラック D のノイズ。ノイズの音色は `%noise_mode`・`%noise_period` も決める。
- 音色は波形と `@env`・`@vib`・`@arp`・`@detune` を全部決め、音量（`v`）は決めない（`basic`・AY / YM の音色集と同じ約束）。測る道具（`pikopiko tone`・MCP の `measure_tone`）で音色集の音色を名前だけ渡すと、表のトラックで鳴らして測る。自分で作った音色は `--track D`（MCP は `track`）でトラックを選ぶ。

## SCC

コナミの MSX 用カートリッジの波形メモリ音源。5 チャンネル（トラック A〜E）が、それぞれ 32 サンプル（符号つき 8 ビット）の波形を持つ。波形は `@wave` で自作でき、内蔵の波形を `@0`〜`@7` で選ぶこともできる。

```text
#synth scc
@wave tri = 0 16 32 48 64 80 96 112 127 112 96 80 64 48 32 16 0 -16 -32 -48 -64 -80 -96 -112 -128 -112 -96 -80 -64 -48 -32 -16
A t140 o4 l8 @wave tri [c e g >c<]4
B t140 o3 l4 @3 [c g]4
```

- `@wave 名前 = 値 …` は、符号つき 8 ビット（-128〜127）をちょうど 32 個書く。トラックで `@wave 名前` と書いた位置で、そのチャンネルの波形メモリを書き換える。`@n`（音色）も波形メモリを書き換えるので、あとから書いたほうが残る。内蔵の波形は 0 = 正弦波、1 = 三角波、2 = のこぎり波、3 = 矩形波（既定）、4 = パルス 25%、5 = パルス 12.5%、6 = オルガン、7 = 奇数倍音。
- 音程は 12 ビットの周期（クロック ÷ 32 ÷ (周期 + 1)）、音量は 4 ビット（`v0`〜`v15`、線形）。
- 実機では 5 チャンネル目が 4 チャンネル目と波形を共有する。既定では 5 チャンネルとも独立にし、`%share=1` で実機と同じ（トラック E がトラック D の波形を使う）にできる。
- クロックは `clock=`（既定は MSX の 3579545）。左右の振り分けは実機にないので `%pan`（0〜16）で持つ。
- 実体は `pikopiko-runtime` の `synth::scc::SccSynth`（`scc` 機能、`no_std`・ヒープなし）。`write_period`・`write_volume` で値を直接書き、`Synth::set_wave` で波形メモリを書き換える。

### 音色集（`#include "@scc/…"`）

`#include "@scc/<種類>"` で音色を読み込み、`$名前` で呼ぶ。決まったトラックでしか出ない音色は、表のトラックで使う。

| 読み込む名前 | トラック | 音色 |
| --- | --- | --- |
| `@scc/lead` | A〜E | `scc_lead`・`scc_soft_lead`・`scc_echo_lead` |
| `@scc/pluck` | A〜E | `scc_pluck`・`scc_fifth_pluck`・`scc_blip_pluck` |
| `@scc/bell` | A〜E | `scc_bell`・`scc_glass_bell`・`scc_chime` |
| `@scc/bass` | A〜E | `scc_bass`・`scc_pluck_bass`・`scc_soft_bass` |
| `@scc/strings` | A〜E | `scc_strings`・`scc_solo_strings`・`scc_tremolo_strings` |
| `@scc/brass` | A〜E | `scc_brass`・`scc_horn`・`scc_fall_brass`・`scc_swell_brass` |
| `@scc/guitar` | A〜E | `scc_guitar`・`scc_power_guitar`・`scc_mute_guitar` |
| `@scc/perc` | A〜E | `scc_timpani`・`scc_steel_drum`・`scc_cowbell` |
| `@scc/fx` | A〜E | `scc_siren`・`scc_riser`・`scc_alarm` |
| `@scc/kick` | A〜E | `scc_kick`・`scc_short_kick`・`scc_punch_kick` |
| `@scc/tom` | A〜E | `scc_tom`・`scc_low_tom`・`scc_drop_tom` |
| `@scc/drums` | | ドラム（kick・tom）の全部 |
| `@scc/all` | | 全部 |

```text
#synth scc
#include "@scc/all"
A t140 $scc_lead v12 o5 l8 [c e g e]4
B $scc_strings v10 o4 l2 [e g]4
C $scc_bass v13 o2 l8 [c c g c]4
D $scc_kick v15 o1 l4 [a $scc_tom a $scc_kick]4
```

- 内蔵の波形（`@0`〜`@7`）を使い分ける。ノイズがないので、ドラムは波形の高さを落とすキックとタムだけ（スネアやハイハットはほかの音源と組み合わせる）。
- 音色は波形と `@env`・`@vib`・`@arp`・`@detune` を全部決め、音量（`v`）は決めない（`basic`・AY / YM の音色集と同じ約束）。測る道具（`pikopiko tone`・MCP の `measure_tone`）で音色集の音色を名前だけ渡すと、表のトラックで鳴らして測る。自分で作った音色は `--track D`（MCP は `track`）でトラックを選ぶ。

## ゲームボーイ（dmg）

ゲームボーイ（DMG）の APU。パルス 2 チャンネル（トラック A・B。A はスイープつき）、波形メモリ 1 チャンネル（トラック C）、ノイズ 1 チャンネル（トラック D）。別名 `gameboy`・`gb`。

```text
#synth dmg
A t150 o4 l8 @1 %sweep_shift=2 %sweep_period=2 [c e g >c<]4
C t150 o3 l4 @1 [c g]4
D t150 %noise_shift=3 %noise_div=2 %noise_width=1 l8 [c r c c]4
```

- パルスの音色番号 `@n` はデューティ（0 = 12.5%、1 = 25%、2 = 50%（既定）、3 = 75%）。トラック C の `@n` は内蔵の波形（0〜7、SCC と同じ並び）を選び、`@wave` で自作の波形にも差し替えられる。波形は 32 個の **4 ビット**で、`@wave` の符号つき 8 ビットの値は上位 4 ビットだけが使われる。
- パルスの音程は 11 ビットの値 X（周波数 = 131072 ÷ (2048 − X)）。波形チャンネルは同じ X でパルスの半分の周波数。音量は 4 ビット。ただしトラック C は 4 段（`v0` = 消音、1〜5 = 25%、6〜10 = 50%、11〜15 = 100%）。
- ノイズ（トラック D）は音の高さを持たず、`%noise_shift`（0〜15。14・15 は実機と同じくノイズが止まる）・`%noise_div`（0〜7）で速さ、`%noise_width`（0 = 15 ビット、1 = 7 ビットの金属的な音）で種類を決める。
- スイープ（`%sweep_shift`・`%sweep_period`・`%sweep_neg`）はトラック A に効く。`%sweep_period` が 1〜7 なら 128Hz の 値 回ごとに動き、0 ならスイープしない（実機のレジスタと同じ値の意味。`2a03` の「(値 + 1) 回ごと」とは違う）。既定の `%sweep_period` は 0 なので、スイープを使うときは `%sweep_shift` と一緒に 1 以上を書く。`%sweep_neg=0` は音程が上がる向き、`1` は下がる向き（実機と同じ）。**`2a03` とは 0・1 の向きが逆**なので、写すときは向きを確かめる。ビブラートやポルタメントで音の高さを動かしても、スイープで動いた分は保たれる。
- クロックは `clock=`（既定 4194304）。実機のチャンネルごとの左右の切り替えの代わりに `%pan`（0〜16）を持つ。
- 実体は `pikopiko-runtime` の `synth::dmg::DmgSynth`（`dmg` 機能、`no_std`・ヒープなし）。

### 音色集（`#include "@gb/…"`）

`#include "@gb/<種類>"` で音色を読み込み、`$名前` で呼ぶ。決まったトラックでしか出ない音色は、表のトラックで使う。

| 読み込む名前 | トラック | 音色 |
| --- | --- | --- |
| `@gb/lead` | A・B | `gb_lead`・`gb_soft_lead`・`gb_echo_lead` |
| `@gb/pluck` | A・B | `gb_pluck`・`gb_fifth_pluck`・`gb_blip_pluck` |
| `@gb/bell` | A・B | `gb_bell`・`gb_glass_bell`・`gb_chime` |
| `@gb/bass` | C | `gb_bass`・`gb_saw_bass`・`gb_soft_bass` |
| `@gb/strings` | A・B | `gb_strings`・`gb_solo_strings`・`gb_tremolo_strings` |
| `@gb/brass` | A・B | `gb_brass`・`gb_fall_brass`・`gb_swell_brass` |
| `@gb/guitar` | A・B | `gb_guitar`・`gb_power_guitar`・`gb_mute_guitar` |
| `@gb/perc` | A・B | `gb_timpani`・`gb_steel_drum`・`gb_cowbell` |
| `@gb/fx` | A・B | `gb_siren`・`gb_riser`・`gb_alarm` |
| `@gb/kick` | A・B | `gb_kick`・`gb_short_kick`・`gb_thin_kick` |
| `@gb/snare` | D | `gb_snare`・`gb_short_snare`・`gb_low_snare` |
| `@gb/hat` | D | `gb_hat`・`gb_open_hat`・`gb_tick_hat` |
| `@gb/crash` | D | `gb_crash`・`gb_dark_crash`・`gb_splash` |
| `@gb/tom` | C | `gb_tom`・`gb_low_tom`・`gb_drop_tom` |
| `@gb/drums` | | ドラム（kick・snare・hat・crash・tom）の全部 |
| `@gb/all` | | 全部 |

```text
#synth dmg
#include "@gb/all"
A t150 $gb_lead v12 o5 l8 [c e g e]4
B $gb_kick v15 o2 l4 [c r c r]4
C $gb_bass v15 o2 l8 [c c g c]4
D $gb_hat v10 l8 [c c $gb_snare c $gb_hat c]4
```

- ベース・タムはトラック C の波形メモリ（音量は 4 段）、キックはパルス（トラック A・B）、スネア・ハイハット・クラッシュはトラック D のノイズ。ノイズの音色は `%noise_width`・`%noise_shift`・`%noise_div` も決める。
- 旋律の音色をトラック A で使うときはスイープを使わない（`%sweep_shift=0`、既定）。
- 音色は波形と `@env`・`@vib`・`@arp`・`@detune` を全部決め、音量（`v`）は決めない（`basic`・AY / YM の音色集と同じ約束）。測る道具（`pikopiko tone`・MCP の `measure_tone`）で音色集の音色を名前だけ渡すと、表のトラックで鳴らして測る。自分で作った音色は `--track D`（MCP は `track`）でトラックを選ぶ。

## 圧電ブザー（buzzer）

DAC を持たないマイコン（ESP32-S3 など）では、PWM の矩形波を圧電ブザー（**パッシブ**ブザー）につないで音を出せる。内蔵音源 `buzzer`（別名 `beep`）は、そのための音源。波形は作らず、「今鳴らす周波数と音色（デューティ比）」だけを決める。マイコンは、それを PWM（ESP32 の LEDC、RP2040 の PWM など）の周波数とデューティ比に反映する。発振回路を内蔵したアクティブブザーは音程を出せないので使えない。

### 曲を書く

```mml
#synth buzzer slot=20
A t150 o5 l8 c e g >c< b g e d
B @1 o3 l4 c g a f
```

- ブザーは**同時に 1 音**しか出せない。トラック（4 本まで）が 2 本以上鳴っていると、`slot` ミリ秒（既定 16）ずつ順番に切り替えて 1 音に混ぜる（速いアルペジオ）。鳴っているのが 1 本だけなら切り替えない。主旋律とベースの 2〜3 本が目安（多いほど 1 本が鳴る間隔が空く）。
- 音色は `@0` = デューティ比 50%（既定）、`@1` = 25%、`@2` = 12.5%。圧電ブザーでは、デューティ比を変えると音量よりも音色（倍音）が変わる。
- 音量 `v1`〜`v15` はどれも同じ大きさで鳴る（`v0` は消音）。`@env` は音を区切る（スタッカートなど）のに使える。音量の設定（オフ・小・大など）は、使う側が回路や PWM で決める。
- `@vib` `@detune` `{ }` `@arp` は効く。ノイズの音色と和音（`'c e g'`）はない。
- PC（CLI・`Player`）で鳴らすと、実機と同じ切り替えの矩形波で鳴る（実機のブザーの再現）。

### 効果音は BGM より優先

効果音の割り込み（[効果音の割り込み・マーカー・通知](03-playback.md#効果音の割り込みマーカー通知)）で効果音を鳴らすと、効果音が借りたチャンネルが鳴っている間は、そのチャンネルだけを鳴らす（BGM は聞こえなくなる）。効果音が終わると、BGM の切り替えに戻る。`Interrupt` は効果音を始めたときと止めたときに、借りているチャンネルを `Synth::set_sfx_mask` で音源に知らせる。

マイコンで鳴らすときは [マイコン・Wasm で鳴らす](08-embedded.md#圧電ブザーを鳴らす) を参照。

## 歌う音源（voice）

録音を使わず、音声学の一般的な値で作った「架空の歌い手」が、旋律を歌詞で歌う音源（PC だけ。`voice` 機能、CLI・MCP では既定で入る）。コーラス・掛け声・ボコーダーのモジュレーターに使う。

```text
#synth voice
A t100 @1 o4 l4 c d e f e d c r e f g a g f e r
#lyrics A かえるのうたが きこえてくるよ
```

- 1 トラックが 1 人（単音、8 人まで）。音の高さは書いた音符のとおり。歌詞は `#lyrics トラック 歌詞` で、音符に書いた順に 1 音節ずつ割り当てる（書き方と使える音は [文法仕様 3.21](../spec.md#321-歌詞)）。`&` でつないだ音は、同じ音節のまま高さを変える。
- 濁音・半濁音（`だ`・`ぱ` など）、拗音（`きゃ`・`しゃ`、1 音符）、`ん`（1 音符。次の音で m・n・ŋ・鼻にかかった母音に変わる）、`っ`（音符を取らず、前の音の終わりを止めて次の子音を拍の頭で鳴らす。「がっこう」は 3 音符）も歌える。し・ち・つ・ふ は本来の音（sh・ch・ts・ɸ）で歌う。
- 音色は組み込みの声：`@0` = `plain`（成人男性、`o3` 前後）、`@1` = `sweet`（甘く柔らかな女の子の声、`o4` 前後）、`@2` = `genki`（元気な掛け声の女の子の声、`o4` 前後）。高すぎる音域では、母音によって大きさがそろわなくなる（倍音が口の共鳴に重なるため）。`sweet` を `o5` で歌うときは `%high=100`（高い音域の補正）でそろう。
- 声の値は `%名前=値`（整数）で上書きできる。`tract`（声道の長さ、%）・`oq`（声帯の開き、%）・`breath`（息、‰）・`bright`（明るさ、%）・`jitter`・`shim`（周期ごとの揺れ、‰）・`vib`（ビブラートの深さ、セント）・`vrate`（速さ、0.1Hz）・`vdelay`（始まるまで、ms）・`cons`（子音の強さ、%）・`smooth`（抑揚のなめらかさ、%）・`drift`（揺らぎ、セント）・`presence`・`ring`（響き、dB）・`swell`（音量の山、%）・`air`（空気感）・`high`（高い音域の補正、%。既定 0 は補正しない）。範囲と説明は `pikopiko synths`。
- 音量 `v`・`@env`・`@vib`・`{ }`、トラックのミキサーの値（`%pan`・`%rev`・`#bus` など。[チップの音源でミキサーを使う](#チップの音源でミキサーを使うpc)と同じ）が使える。
- 同じ声・同じ曲からは同じ音になる。歌い方の計算はライブラリの `pikopiko::voice::render`（音節の列を歌う）と同じ部品。マイコン向けのバイナリでは鳴らせない。

## 独自の音源（Synth）を足す

使う側のクレート（ゲームなど）から音源を足せる。`Synth`（音を作る実体）と `SynthSpec`（検査用の説明）を用意し、`CompileOptions::synths` に音源の一覧（`synth::ALL`）と合わせて渡す。`Player` は `Player::with_spec` で作る（ミキサー・kira には、その `Player` を `play_player` などで渡す）。事前レンダリングは `render_to_vec_with(&song, sr, (MY_SYNTH.create)(song.primary_synth(), sr, トラック数))`。

```rust
use pikopiko::synth::{self, ParamInfo, Synth, SynthConfig, SynthSpec, ToneInfo};
use pikopiko::text::{Catalog, Seg};

/// 矩形波だけの音源。チャンネル（= トラック）ごとに 1 音。
struct MySynth {
    sample_rate: f32,
    ch: Vec<Channel>,
}

#[derive(Clone, Copy, Default)]
struct Channel {
    phase: f32,
    step: f32,
    amp: f32,
    duty: f32,
    key: u8,
    cents_q8: i32,
}

impl Channel {
    fn retune(&mut self, sample_rate: f32) {
        let cents = self.cents_q8 as f32 / 256.0;
        let hz = pikopiko::player::voice::key_to_hz(self.key) as f32 * (cents / 1200.0).exp2();
        self.step = hz / sample_rate;
    }
}

impl Synth for MySynth {
    fn channels(&self) -> usize {
        self.ch.len()
    }
    fn reset(&mut self) {
        // 全チャンネル消音、音色とパラメータは既定値（確保しない）
        for c in &mut self.ch {
            *c = Channel {
                duty: 0.5,
                ..Channel::default()
            };
        }
    }
    fn set_tone(&mut self, _ch: usize, _tone: u8) {} // @n（音色は 1 つだけ）
    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        // %名前=値。param は SynthSpec::params の添字
        if param == 0 {
            self.ch[ch].duty = [0.125, 0.25, 0.5, 0.75][value as usize];
        }
    }
    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        let sr = self.sample_rate;
        let c = &mut self.ch[ch];
        c.key = key;
        c.amp = vel as f32 / 15.0 * 0.2;
        c.retune(sr);
    }
    fn note_off(&mut self, ch: usize) {
        self.ch[ch].amp = 0.0;
    }
    fn set_volume(&mut self, ch: usize, vel: u8) {
        // 鳴っている音の音量だけ変える（@env のエンベロープ）
        self.ch[ch].amp = vel as f32 / 15.0 * 0.2;
    }
    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        // 音程エフェクト（@vib・@detune・@arp・ポルタメント）のずれ（セント × 256）
        let sr = self.sample_rate;
        let c = &mut self.ch[ch];
        c.cents_q8 = cents_q8;
        c.retune(sr);
    }
    fn next(&mut self, audible: u32) -> [f32; 2] {
        // audible のビットが 0 のチャンネル（ミュート）は混ぜない
        let mut s = 0.0;
        for (i, c) in self.ch.iter_mut().enumerate() {
            c.phase = (c.phase + c.step).fract();
            if audible & (1 << i) != 0 {
                s += if c.phase < c.duty { c.amp } else { -c.amp };
            }
        }
        [s, s]
    }
    // ほかに省略できるもの：set_tempo（拍に合わせる処理）、chord_on（和音）、param（今の値。
    // 効果音の割り込みで戻すとき）、tail_frames（余韻）、set_sfx_mask（効果音のチャンネル）
}

/// 説明の文（`pikopiko synths`・MCP の `list_synths` に出る）。キーは `synth::text_key` の形。
/// 文を出さないなら `with_texts` を書かなくてよい。キーの順に並べる（順でないとコンパイルで止まる）。
static TEXTS: [Catalog; 2] = [
    Catalog::new(
        "en",
        &[
            ("synth-mysynth", &[Seg::Lit("My pulse synth")]),
            ("synth-mysynth-param-duty", &[Seg::Lit("Duty cycle")]),
        ],
    ),
    Catalog::new(
        "ja",
        &[
            ("synth-mysynth", &[Seg::Lit("自作の矩形波の音源")]),
            ("synth-mysynth-param-duty", &[Seg::Lit("デューティ比")]),
        ],
    ),
];

static MY_SYNTH: SynthSpec = SynthSpec::new(
    "mysynth",
    4, // トラック数の上限（= チャンネル数）
    |_cfg: &SynthConfig, sample_rate, channels| {
        let mut s = MySynth {
            sample_rate: sample_rate as f32,
            ch: vec![Channel::default(); channels],
        };
        s.reset();
        Box::new(s)
    },
)
.with_texts(&TEXTS)
.with_tones(&[ToneInfo::new(0)], 0) // 音色の一覧と既定の音色
.with_params(&[ParamInfo::new("duty", 0, 3, 2)]) // 名前・最小・最大・既定。音源全体に効くなら .with_scope(Scope::Synth)
.with_key_range(|_| (24, 108));
// ほかに with_polyphony（2 以上で和音 'c e g'。chord_on を実装する）・with_knobs（大まかなつまみ）・
// with_tone_files（組み込みの音色集）・with_check_sample（`#sample` の録音を調べる）などがある。
// 書かない項目は SynthSpec::new の既定の値になる

fn play() -> pikopiko::Player {
    // 内蔵の音源と機能で入れた音源（synth::ALL）に足す
    let mut synths: Vec<&SynthSpec> = synth::ALL.to_vec();
    synths.push(&MY_SYNTH);
    let opts = pikopiko::CompileOptions::default().with_synths(&synths);
    let (song, diags) =
        pikopiko::compile_with("#synth mysynth\nA t150 %duty=1 o5 l8 c e g >c", &opts);
    assert!(diags.is_empty(), "{diags:?}");

    // 独自の音源は Player::new() では作れないので、spec を渡す
    pikopiko::Player::with_spec(Arc::new(song.unwrap()), 48_000, &MY_SYNTH)
}
```

`Synth` のメソッドはすべてオーディオスレッドで呼ばれる。メモリ確保、ロック、I/O、パニックをしないこと（`reset()` も含む）。

- `set_pitch` は、音程エフェクト（ビブラート・デチューン・アルペジオ・ポルタメント）のずれ（セント × 256）を知らせる。音の高さを変えられない音源は何もしなくてよい。
- `param` は、効果音の割り込みでチャンネルを返すときに、効果音が書く前のパラメータの値を読むのに使う。実装しなければ既定値に戻す。`set_sfx_mask` は、効果音が借りているチャンネルを知らせる（`buzzer` のように、効果音を優先して鳴らす音源が使う）。
- 説明の文 `texts` のキーは `synth-<名前>`、`synth-<名前>-tone-<番号>`、`synth-<名前>-param-<名前>` など（`synth::text_key`）。表に無い言語は英語（`en`）の文、それも無ければ空になる。`locales/synths-*.ftl` から `pikopiko-textgen` で作ることもできる。
- イベント列バイナリ（[マイコン・Wasm で鳴らす](08-embedded.md)）でも、`pikopiko-runtime` の `Synth` を `no_std` で実装すれば同じ音源を `Sequencer` で鳴らせる（`SynthSpec` は PC での検査と変換にだけ使う）。
- **使える音源を絞る**（ゲームで使う音源だけを選ばせる）ときも、一覧を `with_synths` に渡す。一覧にない音源の `#synth` は E0501。`#synth` を書かない曲は、一覧に `basic` があれば `basic`、なければ**一覧の先頭**の音源で鳴る（`fm4` を先頭にした一覧なら `fm4`）。鳴らすときは同じ一覧を `pikopiko::synth::player_with(&一覧, 曲, レート)` に渡す（`synth::player` は `synth::all()` から探す）。見つからない音源は黙って `basic` で鳴るので、翻訳と再生で一覧がずれていないかは `synth::missing_synths(&一覧, &曲)`（空なら全部ある）で確かめられる。
- CLI（`pikopiko`）と MCP サーバー（`pikopiko-mcp`）は、決まった音源の一覧（`synth::ALL`）だけを使う。外から音源は足せない。
- `set_tempo` は、`Player` を作ったとき・シークしたとき・テンポ（`t`）かテンポ倍率（`Command::SetTempoScale`）が変わったときに呼ばれる。ディレイや LFO を拍に合わせる音源が使う。
- `chord_on` は、和音 `'c e g'4` を鳴らすときに呼ばれる。`keys` は 2〜`polyphony` 音で、書いた順。`legato` は曲で和音の前に `&` を書いて前の音につないだとき `true`（その前の `note_off` は来ない）。`&` がなければ、隙間なく続く和音でも先に `note_off` が来て `legato` は `false`。既定の実装は「`legato` なら `note_off`、それから 1 音目を `note_on`」で、`polyphony` が 1 の音源には和音が来ない（検査で E0506 になる）。和音はイベント列バイナリにできない。
- `tail_frames` は、曲の終わりで全チャンネルに `note_off` を呼んだ後に一度だけ問い合わせる。返した数だけ `next` を呼んで余韻を鳴らしてから、`is_finished()` が `true` になる。事前レンダリング（`render_to_vec_with` など）の長さにも余韻が入る。ループ再生でループ点へ戻るときは使わない。
- `next_block`・`next_block_with` は、イベントの来ない何フレームかをまとめて作るときに呼ばれる（`next_block_with` は曲の中の録音（ショット）を一緒に渡す形）。結果は `next`（と `mix_input`）を同じ回数続けて呼んだときとビット単位で同じでなければならない。既定の実装はそのとおりに 1 フレームずつ呼ぶので、書かなくてよい。トラックの多い音源が、トラックごとにまとめて作って速くするための口。

## 音色を手で直す口（つまみと書き換え）

生成 AI が作った曲の音色を、エディタなどの画面で人が直すための口。どれも MML のテキストを書き換えた新しいテキストを返すので、使う側はそれを 1 回の書き換えとして入れればよい（元に戻せる）。

- **音色の置き場所**：`pikopiko::composer::edit::timbres(src, &opts)` が、マクロの定義（音符を含まず `@n` か `%` を含む `$名前 = …`）と、トラックの頭（最初の音符・休符・和音・ループなどより前の `@n`・`%`・`$名前`）を返す。今の音色 `tone`・`params`（トラックは頭で呼ぶマクロの値の上に自分の値を重ねたもの）と、呼んでいるマクロ `macros` も持つ。`#include` で読み込んだ定義は含まない。
- **値の書き換え**：`edit::set_timbre_params(src, &target, &[("cutoff", 80)], &opts)`。置き場所に同じ名前があれば最後のものを書き換え、なければ置き場所の最後に足す（トラックに書けば、呼んでいるマクロの値を上書きする）。途中で時間をかけて動かす `%cutoff=100,2` は書き換えない。
- **候補への差し替え**：`edit::replace_timbre(src, &target, preset.body, &opts)`。置き場所の `@n`・`%`・`$名前` を消し、最初の位置に新しい中身を入れる（間にある `o4` `v12` などは残す）。
- **大まかなつまみ**：`SynthSpec::knobs`（`Knob`）。つまみは動かすパラメータと 1 段あたりの変化量を持ち、`knob.values(spec, 段, &今の値)` が新しい値を返す（段は -`KNOB_STEPS`〜+`KNOB_STEPS` の相対、パラメータの範囲の端で止める）。表示名と説明は `knob_label`・`knob_description`（キーは `synth-<音源>-knob-<名前>` と `…-help`）。独自の音源でも、`SynthSpec::with_knobs` で渡せば同じ画面で使える。

元のテキストか書き換えた結果に誤りがあると、診断を `Err` で返す（範囲の外の値など）。

## トラックごとの音源（Voice）を差し替える

差し替え方は2通りある。

- **トラックごとの単音の音源**を差し替える：`Voice` トレイトを実装し、`Player::with_voices()` を使う（この節）。
- **音源全体**（チャンネル間で共有する部品があるもの）を足す：`Synth` トレイトと `SynthSpec` を実装する（[独自の音源を足す](#独自の音源synthを足す)）。

`Voice` トレイトを実装し、`Player::with_voices()` にトラックごとの作り方を渡す。

```rust
struct Sine { phase: f32, step: f32, amp: f32, sr: f32 }

impl pikopiko::Voice for Sine {
    fn set_tone(&mut self, _tone: u8) {}
    fn note_on(&mut self, key: u8, vel: u8) {
        self.step = pikopiko::player::voice::key_to_hz(key) as f32 / self.sr;
        self.amp = vel as f32 / 15.0 * 0.25;
    }
    fn note_off(&mut self) { self.amp = 0.0; }
    fn set_volume(&mut self, vel: u8) { self.amp = vel as f32 / 15.0 * 0.25; }
    fn next(&mut self) -> f32 {
        self.phase = (self.phase + self.step).fract();
        (self.phase * std::f32::consts::TAU).sin() * self.amp
    }
}

let sr = 48_000;
let (player, warnings) = pikopiko::Player::with_voices(song, sr, |track| {
    if track == 0 {
        Box::new(Sine { phase: 0.0, step: 0.0, amp: 0.0, sr: sr as f32 })
    } else {
        Box::new(pikopiko::SynthVoice::new(sr))
    }
});
for w in &warnings {
    eprintln!("{} {}", w.code, w.message());
}
```

`next()` はオーディオスレッドで1サンプルごとに呼ばれる。メモリ確保やロックをしないこと。`note_on()` は、音が鳴っている最中に呼ばれることがある（`&` によるレガート）。

`with_voices()` は、音源で鳴らせないものを曲が使っていれば警告を一緒に返す（トラックごとに最初の 1 か所。再生はでき、その部分だけが効かない）。

| コード | 内容 | 対処 |
| --- | --- | --- |
| W0109 | ビブラート・デチューン・アルペジオ・ポルタメント（[音程エフェクト（ビブラート・デチューン・アルペジオ・ポルタメント）](04-mml.md#音程エフェクトビブラートデチューンアルペジオポルタメント)）を使うトラックの音源が、音の高さをずらせない | `set_pitch()`（音の高さのずれ、セント × 256）を実装し、`supports_pitch()` で `true` を返す。内蔵の `SynthVoice` は対応している |
| W0110 | 和音を使っている。`Voice` は単音なので、1 音目だけが鳴る | 和音を鳴らすには、同時発音のできる音源（`va` など）で鳴らす（`Player::with_spec`） |

```rust
impl pikopiko::Voice for Sine {
    // …（上と同じ）
    fn set_pitch(&mut self, cents_q8: i32) { self.pitch_q8 = cents_q8; } // 次の音の周期に反映する
    fn supports_pitch(&self) -> bool { true }
}
```
