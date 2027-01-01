# 効果音音源（sfx・sfx-hd）

## 効果音音源 sfx（レトロ系）

`sfx` は、ゲームの効果音（コイン、レーザー、爆発、パワーアップ、ダメージ、ジャンプ、選択音）を作る音源。sfxr / bfxr の系統で、音符の並びではなく、パラメータ 1 組（波形、エンベロープ、音の高さの掃引と加速、ビブラート、アルペジオ、デューティの掃引、リピート、フィルター、フランジャー）で 1 回の音が決まる。

2 つの層でできている。

- **合成エンジン**（`SfxParams`・`Voice`・`render_mono`・`generate`・`mutate`）：MML を知らない。**整数だけ**で計算し、ヒープを使わないので、`no_std` のマイコンでも動く（`--no-default-features`）。同じパラメータ・サンプルレートなら、どの機種でも同じ音になる。
- **音源**（`synth` 機能、既定で入る）：`#synth sfx` で選べる MML の音源。`va` と同じく独自の記法は持たず、`@n` で音色、`%名前=値` でパラメータを書く。

### 使えるようにする

| 使い方 | 方法 |
| --- | --- |
| ライブラリ | `pikopiko` の `sfx` 機能を入れ、`pikopiko::synth::compile` / `player` / `render` を使う。合成エンジンだけ（マイコンなど）なら `pikopiko-runtime` の `sfx` 機能（`pikopiko_runtime::synth::sfx`。`no_std`・ヒープなし。`alloc` 機能で `render_vec` と `to_text`）。曲をイベント列バイナリにしてマイコンで鳴らすなら、同じ機能の `SfxSynth`（[効果音音源 sfx を鳴らす](08-embedded.md#効果音音源-sfx-を鳴らす)） |
| CLI | 既定のビルドで使える（`sfx` 機能が既定で入る）。`check`・`info`・`render`・`play`・`synths` で `#synth sfx` を扱える |
| MCP | 既定のビルドで使える。`check_mml`・`describe_mml`・`render_mml`・`list_synths` で扱える |

機能を外したビルドで `#synth sfx` と書くと、E0501（その音源はない）になる。

```rust
use std::sync::Arc;

// MML で
let src = "#synth sfx\nA @0 o4 c4 @1 %freq=96 c4 @2 o3 c2";
let (song, diags) = pikopiko::synth::compile(src);   // 内蔵の音源と、機能で入れた拡張音源を選べる設定で解析する
assert!(diags.is_empty());
let song = Arc::new(song.unwrap());
let mut player = pikopiko::synth::player(song.clone(), 48_000);
let pcm = pikopiko::synth::render(&song, 48_000, 0);  // 最後の効果音が鳴り終わるまで書き出す

// Rust の API で（MML なし）
use pikopiko::synth::sfx::{generate, mutate, render_mono, Category, SfxParams};
let p = generate(Category::Laser, 42);            // シード 42 のレーザー（同じシードなら同じ音）
let q = mutate(&p, 7, 30);                        // 少し変える（量 30%）
let mut buf = [0i16; 48_000];                     // ヒープなし：モノラルの i16
let n = render_mono(&q, 48_000, &mut buf);
let text = q.to_text();                           // "@1 %freq=… …"（MML にそのまま貼れる）
assert_eq!(SfxParams::parse(&text).unwrap(), q);  // 読み戻すと同じ値
```

自分の `CompileOptions` を使うときは、`synths` に `pikopiko::synth::ALL` を渡す（[拡張音源 va（バーチャルアナログ）](06-va.md)と同じ）。

### 書き方

```text
#synth sfx
A @0 o4 c4                    ; コイン
B @1 %freq=96 %flange=20 r4 c4   ; レーザー（高めに、フランジャーで厚く）
C @2 o3 r2 c2                 ; 爆発（1 オクターブ下）
```

- **音符 1 つで効果音を頭から 1 回鳴らす**（ワンショット）。音符の長さは鳴らす時刻だけを決め、効果音は短い音符でも最後まで鳴る。曲の終わりで鳴っている効果音も、鳴り終わるまで書き出す（`Synth::tail_frames`、最大 10 秒）。
- **音符の高さで音程がずれる**：`o4 c` が `%freq` の高さ。`o5 c` なら 1 オクターブ上、`o4 g` なら 7 半音上。`@vib` `@detune` `{ }`（[音程エフェクト（ビブラート・デチューン・アルペジオ・ポルタメント）](04-mml.md#音程エフェクトビブラートデチューンアルペジオポルタメント)）・`k` も効く。
- **`@n` を書くと、すべてのパラメータがそのカテゴリのプリセットに戻る**。細かい調整は `@n` の後に `%` で書く（`@1 %freq=80`）。`%` は次に鳴らす音から効く。
- 同じトラックで鳴らし直すと、前の音は 2ms で絞って消す（プチノイズを出さない）。重ねて鳴らしたいときはトラックを分ける。トラックは 8 本まで。
- `v`（0〜15）と `@env` で音量を変えられる。和音は書けない（`polyphony` 1）。
- PC で鳴らすとき、パンと全体のリミッターは `va` と同じトラックのミキサーがかける（音源によらない共通の部品）。`va` のトラックとエフェクトのパラメータ（`trim`・`fader`・`comp`・`eq…`・`rev`・`dly`・`cho`・`bus` など。[va の章](06-va.md)の表）もそのまま書ける。`vol` はマイコンでも効くよう合成エンジンがかける。ショット（`@shot`）の音も全体のリミッターの前に足し、`duck` を書いたトラックはショットで沈む。`rrev`（逆再生リバーブ。`#synth va` の `rrev_lead` が要る）と `reso`（弦の共鳴。`va` の弦の音色の音）は、効果音の音源では働かない。曲の中のバスと出口（`#bus`・`#out 名前 %値…`・`%bus=名前`）とミキサーの値の書き方（`%mix.名前`）も書ける（文法仕様の 3.20）。

| 音色 | カテゴリ |
| --- | --- |
| `@0` | コイン・アイテムを取る音（既定） |
| `@1` | レーザー・弾を撃つ音 |
| `@2` | 爆発 |
| `@3` | パワーアップ |
| `@4` | ダメージ・当たった音 |
| `@5` | ジャンプ |
| `@6` | 選択音 |
| `@7` | 素の音（方形波を短く。自分で作るときの出発点） |

パラメータ（すべてトラック単位。既定値は `@n` のプリセットによる）。掃引など符号のある量は、100 を「なし」とした 0〜200 で書く。

| パラメータ | 範囲 | 内容 |
| --- | --- | --- |
| `wave` | 0〜4 | 波形。0 = 矩形波、1 = 鋸歯状波、2 = 正弦波、3 = ノイズ、4 = 三角波 |
| `freq` | 0〜127 | 始まりの音の高さ（ノート番号。`o4 c` で鳴らしたときの高さ。60 = o4 c、69 = o4 a） |
| `slide` | 0〜200 | 音の高さの掃引。100 = なし。100 からの差 d に対して d³/1000 半音/秒（±100 で ±1000 半音/秒） |
| `dslide` | 0〜200 | 掃引の加速。100 = なし。d³/100 半音/秒² |
| `min_freq` | 0〜127 | 音の高さがこのノート番号より下がったら止める。0 = 止めない |
| `vib_depth` | 0〜100 | ビブラートの深さ（10 セント単位） |
| `vib_speed` | 0〜100 | ビブラートの速さ（0.5Hz 単位） |
| `arp` | 0〜96 | `arp_time` の後に跳ぶ量。48 = なし、48 からの差が半音の数 |
| `arp_time` | 0〜255 | 跳ぶまでの時間（10ms 単位）。0 = 跳ばない |
| `attack` | 0〜300 | 立ち上がりの時間（10ms 単位） |
| `sustain` | 0〜300 | 音量を保つ時間（10ms 単位） |
| `punch` | 0〜100 | `sustain` の始めに音量を持ち上げる量（%） |
| `decay` | 1〜300 | 音量が 0 まで下がる時間（10ms 単位） |
| `duty` | 1〜99 | 矩形波のデューティ比（%）。50 = 方形波 |
| `duty_sweep` | 0〜200 | デューティ比の掃引。100 = なし、差 × 4 %/秒 |
| `repeat` | 0〜255 | 音の高さ・アルペジオ・デューティを頭に戻す間隔（10ms 単位）。0 = 戻さない |
| `lpf` | 0〜100 | ローパスの周波数（30Hz × 2^(値/10)）。100 = かけない |
| `lpf_sweep` | 0〜200 | ローパスの掃引。100 = なし、差 × 1/秒（`lpf` の単位） |
| `lpf_res` | 0〜100 | ローパスの共振 |
| `hpf` | 0〜100 | ハイパスの周波数（30Hz × 2^(値/10)）。0 = かけない |
| `hpf_sweep` | 0〜200 | ハイパスの掃引。100 = なし |
| `flange` | 0〜100 | フランジャーの遅れ（0.1ms 単位）。0 = かけない |
| `flange_sweep` | 0〜200 | フランジャーの遅れの掃引。100 = なし、差 × 0.05 ms/秒 |
| `vol` | 0〜100 | 音量（%）。合成エンジンがかける（マイコンでも効く） |
| `pan` | 0〜16 | パン位置。0 = 左、8 = 中央、16 = 右（トラックのミキサーのパン） |
| `alias` | 0〜1 | 1 = 発振器を 4 倍の細かさで計算して平均するのをやめ、前の音にする（高い音で折り返しのざらつきが出る）。0 = 折り返しを減らす |
| `master` | 0〜200 | 全体の大きさ（トラックのミキサーの値。既定 200 で、トラックのミキサーに載せる前と同じ大きさ） |

このほかのトラックのミキサーのパラメータ（`trim`・`fader`・`comp`・`eq…`・`rev`・`dly`・`cho`・`bus` など）の範囲と既定は、[va の章](06-va.md)の表と同じ。

### プリセットとランダム生成

`@n` のほかに、よく使う音をマクロ用のプリセットとして用意している（`pikopiko::synth::sfx::presets`。使い方は [プリセット](06-va.md#プリセット) と同じ）。`pikopiko synths` と MCP の `list_synths` に、名前・種類・説明・マクロの行が載る。

プリセットは組み込みの音色集としても読める。`#include "@sfx/<カテゴリ>"`（`pickup`・`shoot`・`explosion`・`powerup`・`hit`・`jump`・`ui`、全部なら `@sfx/all`）を曲の先頭に書くと、そのカテゴリのプリセットがマクロとして読み込まれ、マクロの行を書き写さずにトラックで `$名前` と呼べる。

```mml
#synth sfx
#include "@sfx/shoot"
A $laser_heavy o4 c4 $shot o5 c4
```

| 種類 | 名前 |
| --- | --- |
| 取る音（`pickup`） | `coin`、`coin_double`、`item_get`、`heart` |
| 撃つ音（`shoot`） | `laser`、`laser_heavy`、`shot`、`laser_rapid` |
| 爆発（`explosion`） | `explosion`、`explosion_big`、`explosion_small`、`explosion_far` |
| パワーアップ（`powerup`） | `powerup`、`levelup`、`powerup_fast`、`powerdown` |
| ダメージ（`hit`） | `hit`、`hit_noise`、`hit_heavy`、`hit_soft` |
| ジャンプ（`jump`） | `jump`、`jump_high`、`jump_low`、`jump_double` |
| UI（`ui`） | `select`、`confirm`、`cancel`、`cursor`、`error_buzz` |

```text
#synth sfx
$laser_heavy = @1 %wave=1 %freq=92 %slide=58 %min_freq=30 %sustain=20 %decay=30 %flange=25 %flange_sweep=70
A $laser_heavy %vol=40 o4 c4 d4 e4
```

**ランダム生成**：`generate(カテゴリ, シード)` はカテゴリごとの決まった作り方で、シードから効果音のパラメータを作る（sfxr の「カテゴリのボタン」に当たる）。`mutate(パラメータ, シード, 量)` は少しだけ変える。つまみの画面などが値の並び（`values()` と同じ順）だけを持っているときは、`SfxParams::from_values(&値)` で作れる（範囲の外は丸める。数が違えば `None`）。音色（カテゴリ）ごとの既定値は、音源の説明の JSON（`pikopiko synths --json`・`report::synth_catalog`）の `tones[].params` にある。どちらも同じ引数なら同じ結果になるので、気に入った音はシードを控えるか、`to_text()` のテキストを MML に貼って残す。

- 試聴用に、カテゴリ・プリセット・ランダム生成の音を WAV に書き出す例がある：`cargo run -p pikopiko --example sfx_export --features sfx -- 出力先 [シード]`（ランダム生成のテキストも出す）。
- テキストは「差が一番少ない `@n` ＋ 差の `%`」の形（`write_text_auto`）。基準の `@n` を決めたいときは `write_text(Category::Laser, &mut s)`。

### 注意点

- 合成エンジンは整数だけで計算する（内蔵音源と同じ方針）。同じパラメータ・サンプルレートなら、機種が違っても同じサンプル列になる（`crates/pikopiko/tests/integration/sfx_determinism.rs`）。PC の音源は、その音をトラックのミキサー（浮動小数点。`libm` で機種によらず同じ）に通す。PC 用の書き出し `pikopiko::synth::sfx::render`（ステレオ）は音源で `v15` で鳴らした音と同じで、リミッターに当たらない大きさなら合成エンジンだけの音（`render_mono`・`render_vec`）ともほぼ同じ。
- 音の高さ・デューティ・アルペジオ・ビブラートはサンプルごとに動く。フィルターの係数は 16 サンプルごとに計算し直す。ローパスの周波数は、サンプルレートの約 1/8 で頭打ちになる（それより上は `lpf=100` でかけないのと近い）。
- フランジャーの遅れは 1024 サンプルまで（96kHz では約 10ms で頭打ち）。
- `render()` の中ではメモリを確保しない（`crates/pikopiko/tests/sfx_realtime.rs`）。合成エンジンの `render_mono` もヒープを使わない。
- 効果音は前もって音にして鳴らすのが基本（[事前レンダリング（効果音・WAV）](03-playback.md#事前レンダリング効果音wav)）。モノラル i16 で持てば 1 秒で約 88KB（44.1kHz）。
- イベント列バイナリにすれば、マイコンでも `pikopiko-runtime` の `SfxSynth`（`sfx` 機能）で同じ音で鳴らせる（[効果音音源 sfx を鳴らす](08-embedded.md#効果音音源-sfx-を鳴らす)）。PC のトラックのミキサーの値はバイナリでは使われない（W0122）。

## 効果音音源 sfx-hd（現代系）

`sfx-hd` は、層を重ねた厚い現代系の効果音（レーザー、ブラスター、爆発、打撃、アイテム、UI 音、風切り音、チャージ、電撃）を作る音源。1 つの音（パッチ）は **4 つの層** の和で、層ごとに音源・音量のエンベロープ・音の高さの掃引・フィルター（周波数の掃引つき）・遅れを持つ。全体にディストーション、リバーブ、リミッターをかける。

`sfx`（[効果音音源 sfx（レトロ系）](#効果音音源-sfxレトロ系)）と同じく 2 つの層でできている。

- **合成エンジン**（`HdParams`・`Voice`・`render`・`render_mono`・`generate`・`mutate`）：MML を知らない。浮動小数点で計算し、三角関数・指数関数は `libm` で計算するので、同じパラメータ・サンプルレートなら機種をまたいで同じ音になる。
- **音源**：`#synth sfx-hd` で選べる MML の音源。`@n` で音色（カテゴリ）、`%名前=値` でパラメータを書く。

### 使えるようにする

| 使い方 | 方法 |
| --- | --- |
| ライブラリ | `pikopiko` の `sfx-hd` 機能を入れ、`pikopiko::synth::compile` / `player` / `render` を使う。合成エンジンだけなら `pikopiko::synth::sfx_hd::render`（ステレオ）・`render_mono` |
| CLI | 既定のビルドで使える（`sfx-hd` 機能が既定で入る） |
| MCP | 既定のビルドで使える |

```rust
// MML で
let src = "#synth sfx-hd\nA @0 o4 c4 @2 o3 c2";
let (song, diags) = pikopiko::synth::compile(src);
assert!(diags.is_empty());
let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0); // 余韻まで書き出す

// Rust の API で
use pikopiko::synth::sfx_hd::{generate, mutate, render, Category, HdParams};
let p = mutate(&generate(Category::Blaster, 42), 7, 30);
let stereo = render(&p, 48_000);                 // 歪み・パン・リバーブ・リミッターまで（v15 の音源と同じ音）
let text = p.to_text();                          // "@1 %l1_decay=… …"（MML にそのまま貼れる）
assert_eq!(HdParams::parse(&text).unwrap(), p);
```

### 書き方

```text
#synth sfx-hd
A @1 o4 c8 c8 c4                ; ブラスター
B @2 o3 r2 c2                   ; 爆発（1 オクターブ下）
C @0 %l1_pend=52 %drive=50 r4 c4  ; 太めのレーザー
```

- 音符 1 つで効果音を頭から 1 回鳴らす（ワンショット）。`o4 c` が基準で、音符の高さで **音程とフィルターの周波数** が一緒にずれる（高い音符ほど明るい音になる）。曲の終わりで鳴っている効果音とリバーブの余韻は、鳴り終わるまで書き出す（最大 10 秒）。
- `@n` を書くと、すべてのパラメータがそのカテゴリのプリセットに戻る。`%` は `@n` の後に書く。
- トラックは 8 本まで。歪み・音量・パン・リバーブ・リミッターは、`va` と同じトラックのミキサーがかける（音源によらない共通の部品）。`va` のトラックとエフェクトのパラメータ（`trim`・`fader`・`comp`・`eq…`・`dly`・`cho`・`bus` など。[va の章](06-va.md)の表）もそのまま書ける。全体の出力は先読みのリミッターを通る。ショット（`@shot`）の音もリミッターの前に足し、`duck` を書いたトラックはショットで沈む（`rrev`・`reso` は働かない）。`v`・`@env`・`@vib`・`@detune`・`{ }` も効く。

| 音色 | カテゴリ |
| --- | --- |
| `@0` | レーザー（既定） |
| `@1` | ブラスター・銃の発射音 |
| `@2` | 爆発 |
| `@3` | 打撃・当たった音 |
| `@4` | アイテムを取る音 |
| `@5` | UI のクリック音 |
| `@6` | UI の決定音 |
| `@7` | 風切り音 |
| `@8` | チャージ |
| `@9` | 電撃 |

**層のパラメータ**：`lN_` の `N` は層の番号（1〜4）。たとえば `%l2_decay=400`。既定は「鳴らない素の状態」の値で、実際の値は `@n` のプリセットによる。

| パラメータ | 範囲 | 既定 | 内容 |
| --- | --- | --- | --- |
| `lN_src` | 0〜6 | 0 | 音源。0 = なし、1 = 正弦波、2 = 三角波、3 = 鋸歯状波、4 = 矩形波、5 = ノイズ、6 = 金属音（6 つの矩形波を半端な比で重ねる） |
| `lN_level` | 0〜100 | 80 | 音量（%） |
| `lN_pitch` | 0〜127 | 60 | 始まりの音の高さ（ノート番号。o4 c で鳴らしたとき。ノイズでは使わない） |
| `lN_pend` | 0〜127 | 60 | 終わりの音の高さ（ノート番号）。pitch から ptime かけて近づく |
| `lN_ptime` | 1〜2000 | 100 | 音の高さが pend に着くまでの時間（ms）。初めに速く、後でゆっくり動く |
| `lN_attack` | 0〜1000 | 0 | 立ち上がりの時間（ms） |
| `lN_decay` | 1〜5000 | 300 | 立ち上がった後、-60dB まで下がる時間（ms） |
| `lN_delay` | 0〜1000 | 0 | 鳴り始めるまでの遅れ（ms） |
| `lN_ftype` | 0〜2 | 0 | フィルターの種類。0 = ローパス、1 = ハイパス、2 = バンドパス |
| `lN_cut` | 0〜135 | 135 | フィルターの始まりの周波数（ノート番号と同じ目盛り。69 = 440Hz、135 = 約 20kHz）。音符の高さに合わせて動く |
| `lN_cend` | 0〜135 | 135 | フィルターの終わりの周波数。attack と decay の間に cut から直線で動く |
| `lN_res` | 0〜100 | 0 | フィルターの共振（レゾナンス） |

**全体のパラメータ**：

| パラメータ | 範囲 | 既定 | 内容 |
| --- | --- | --- | --- |
| `drive` | 0〜100 | 0 | 歪みの強さ。トラックのミキサーの歪み `tdrive` に書く別名。歪ませても小さくならないよう、`fader` を `vol` ×（1 + `drive` / 60）にする（上限 200） |
| `rev` | 0〜100 | 0 | トラックのミキサーのリバーブに送る量（%） |
| `rev_size` | 0〜100 | 50 | リバーブの広さ（残響の長さ）。リバーブは音源全体で 1 つなので、最後に書いた値になる |
| `length` | 10〜400 | 100 | すべての時間（ptime・attack・decay・delay）に掛ける倍率（%） |
| `vol` | 0〜100 | 70 | 音量（%）。トラックのミキサーの `fader` に書く別名（`drive` の分の戻しを掛ける。`vol` か `drive` を書くと `fader` は書き直される） |
| `pan` | 0〜16 | 8 | パン位置。0 = 左、8 = 中央、16 = 右 |
| `master` | 0〜200 | 200 | 全体の大きさ（トラックのミキサーの値。`sfx-hd` では既定を 200 にして、トラックのミキサーに載せる前と同じ大きさにしている） |

このほかのトラックのミキサーのパラメータ（`trim`・`fader`・`comp`・`eq…`・`dly`・`cho`・`bus` など）の範囲と既定は、[va の章](06-va.md)の表と同じ。

### プリセットとランダム生成

マクロ用のプリセット（`pikopiko::synth::sfx_hd::presets`）。`sfx` のプリセットと同じ曲に並べてもぶつからないよう、名前は `hd_` で始める。組み込みの音色集としても読める：`#include "@sfx-hd/<カテゴリ>"`（`shoot`・`explosion`・`hit`・`pickup`・`ui`・`move`・`powerup`、全部なら `@sfx-hd/all`）を曲の先頭に書くと、そのカテゴリのプリセットがマクロとして読み込まれ、トラックで `$hd_…` と呼べる。

| 種類 | 名前 |
| --- | --- |
| 撃つ音（`shoot`） | `hd_laser`、`hd_laser_heavy`、`hd_blaster`、`hd_shotgun` |
| 爆発（`explosion`） | `hd_explosion`、`hd_explosion_big`、`hd_explosion_small` |
| 当たる音（`hit`） | `hd_impact`、`hd_hit_metal`、`hd_zap` |
| 取る音（`pickup`） | `hd_pickup`、`hd_coin`、`hd_ding` |
| UI（`ui`） | `hd_click`、`hd_confirm`、`hd_cancel`、`hd_error` |
| 動き（`move`） | `hd_whoosh`、`hd_dash`、`hd_swipe` |
| パワーアップ（`powerup`） | `hd_charge`、`hd_boost`、`hd_levelup` |

```text
#synth sfx-hd
$hd_explosion_big = @2 %length=160 %l2_pend=24 %drive=60 %rev=50 %rev_size=90
A $hd_explosion_big o3 c1
```

- `generate(カテゴリ, シード)` はカテゴリのプリセットから始め、層の構成は保ったまま、全体の高さ・長さ（`length`）・層ごとの音量・減衰・フィルター・強さを幅の中で動かす。`mutate(パラメータ, シード, 量)` は層の音源・フィルターの種類・パン以外を少し変える。どちらも同じ引数なら同じ結果。
- 試聴用：`cargo run -p pikopiko --example sfx_hd_export --features sfx-hd -- 出力先 [シード]`。

### 注意点

- 浮動小数点で計算する（`libm`）。同じパラメータ・サンプルレートなら機種が違っても同じサンプル列になる（`crates/pikopiko/tests/integration/sfx_hd_determinism.rs`）。
- リアルタイムでは `sfx` より重い（4 層 × フィルター、トラックのミキサー）。スマートフォンやゲームでは、ロード時に `render` で前もって音にして鳴らすのを基本にする（[事前レンダリング（効果音・WAV）](03-playback.md#事前レンダリング効果音wav)）。
- 層の立ち上がりは最短 1ms（波形の途中から急に鳴り始めるプチノイズを防ぐ）。金属音（`src=6`）は帯域を制限しない矩形波を重ねるので、ハイパスかバンドパスと合わせて使う。
- `render()` の中ではメモリを確保しない（`crates/pikopiko/tests/sfx_hd_realtime.rs`）。トラックのミキサーの遅延バッファは音源を作るときに確保する。
- イベント列バイナリ（[マイコン・Wasm で鳴らす（イベント列バイナリ）](08-embedded.md)）のランタイム層には無い（マイコンでは鳴らせない）。
