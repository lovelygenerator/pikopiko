# 再生とゲームへの組み込み

## 再生（Player）

### 操作（Command）

再生中の操作は `handle()` に `Command` を渡す。`handle()` もメモリ確保をしないので、オーディオスレッドで呼んでよい。

| Command | 動作 |
| --- | --- |
| `Play` | 再生。一時停止からは続きから、終わった後なら範囲の先頭から |
| `Pause` | 一時停止（位置を保つ） |
| `Stop` | 停止して範囲の先頭に戻る（一時停止状態になる） |
| `SetVolume(f32)` | 全体の音量。1.0 が等倍 |
| `SetTempoScale(f32)` | テンポ倍率（0.01〜100.0）。2.0 で倍速 |
| `SetLooping(bool)` | 終わりまで来たらループ点 `*`（なければ範囲の先頭）に戻る |
| `SetLoopLimit(Option<u32>)` | ループで戻る回数の上限（`None` で無限） |
| `Seek(tick)` | 指定tickへ移動 |
| `SetMute { track, muted }` | トラックを消音 |
| `SetSolo(Some(track))` / `SetSolo(None)` | 1トラックだけを鳴らす / 解除 |
| `SetRange { start, end }` | tick の範囲だけを再生（`end: None` で最後まで）。設定すると `start` に移動する |
| `SetTranspose(半音)` | 再生中の移調（−24〜24）。送った後に始まる音から効き、鳴っている音はそのまま。ノイズだけの音色（AY の `@1` など）には効かず、音源の音域の外に出る音は 1 オクターブ単位で内側へ折り返す（通知 `Transposed`）。`va` ではノイズ・クラップ・ハット・スネア・シンバルが対象外。曲の中の `k` とは足し合わさる。マイコンでは `Sequencer::set_transpose`（範囲再生は `Sequencer::set_range`）で同じ音になる |

`track` はトラック名の番号（`A` = 0、`B` = 1、…。書いた順ではない）で、音源のチャンネルの番号と同じ。途中を書かなかった名前も空のトラックとして数える。名前との対応は `song.tracks`（`vec!["A", "B", ...]`）にある。

tick は4分音符 = 10080（`pikopiko::PPQ`。7 連符・9 連符も整数で表せる）。例えば4/4拍子の3小節目の頭は `10080 * 4 * 2 = 80640`。MML に書く tick の音長 `c%120`（spec.md 3.1）は全音符 = 1920 の表記上の tick で、内部の tick はその 21 倍（`pikopiko::NOTATION_SCALE`）。

### 状態を読む

| メソッド | 内容 |
| --- | --- |
| `is_finished()` | 最後まで再生し終えた（ループ再生中は false のまま） |
| `is_paused()` | 一時停止中 |
| `loops_done()` | ループで戻った回数 |
| `position()` | 現在のtick |
| `sounding_spans()` | いま鳴っている音符のソース位置（エディタの再生カーソル用など） |
| `song()` | 再生中の `Arc<Song>` |

### シークしたときの挙動

- 鳴っていた音はいったん止まる。シーク先の途中から始まる音は鳴らず、次の音符から鳴る。
- 音色とテンポは、シーク先の時点の値に戻る。

## 事前レンダリング（効果音・WAV）

効果音やジングルは、ロード時にサンプル配列にしておくと扱いやすい。

```rust
let se = pikopiko::compile("A t240 @0 o6 l32 c e g >c")?;
let samples: Vec<[f32; 2]> = pikopiko::render_to_vec(&se, 48_000);
// samples.len() は曲の長さちょうど（t240 の32分音符4つ = 0.125 秒 = 6000 フレーム）
```

ループ設定は無視され、曲の終わりまでを1回だけ書き出す。WAV ファイルにしたいときは CLI の `pikopiko render` が使える。

## ゲームエンジンへの組み込み

### スレッドの分け方

1. **ロード時（ゲームスレッド）**: `compile()` で `Song` を作り、`Arc<Song>` にする。解析はメモリ確保を伴うので、オーディオスレッドではやらない。
2. **オーディオスレッド**: `Player` を持ち、コールバックで `render()` を呼ぶ。
3. **操作**: ゲームスレッドからの `Command` は、ロックフリーのリングバッファ（`rtrb` など）で送り、コールバックの先頭で `handle()` する。

`Player` は `Send` なので、作ってからオーディオスレッドへ移せる。`Player::new()` 自体はメモリ確保をするので、コールバックの外で作る。

### ミキサーで鳴らす（output 機能）

`output` 機能の `pikopiko::mixer` は、既定の出力デバイスを開いて、複数の曲と効果音を混ぜて鳴らすミキサーを動かす。オーディオスレッドの扱い（[スレッドの分け方](#スレッドの分け方) の約束）はクレートの中で済ませてある。ゲームの BGM と効果音を 1 本の出力で鳴らすための、バス・クリップ・先読み・曲の切り替えもある（[ゲームの BGM と効果音](#ゲームの-bgm-と効果音)）。既定の出力デバイスが変わると（ヘッドホンの抜き差しなど）、開き直して鳴らし続ける。

```toml
[dependencies]
pikopiko = { version = "0.4", features = ["output"] }
```

Linux では ALSA の開発用ファイルが要る（Debian / Ubuntu なら `sudo apt install libasound2-dev`）。

```rust
use std::sync::Arc;
use pikopiko::Command;

let mut out = pikopiko::output::Output::open_default()?;   // 既定のデバイスを開く

// ロード時に曲を作っておく
let bgm = Arc::new(pikopiko::compile(include_str!("bgm.mml")).unwrap());
let jump = Arc::new(pikopiko::compile("A t240 @1 o5 l32 c e g >c").unwrap());

let bgm_id = out.play_looped(bgm)?;     // ループ点 `*` へ戻りながら鳴り続ける
out.play(jump.clone())?;                // 1回鳴って、終わると自動で取り除かれる

out.send(bgm_id, Command::SetTempoScale(1.2))?;  // 再生中の曲を操作する
out.stop(bgm_id)?;                               // 止めて取り除く

// フェードで BGM を切り替える（use std::time::Duration;。title・stage は bgm と同じく作った曲）
let title_id = out.play_looped(title)?;
// …
out.fade_out_and_stop(title_id, Duration::from_secs(2))?;                   // 2 秒で下げて取り除く
let stage_id = out.play_looped_with_fade_in(stage, Duration::from_secs(2))?; // 無音から 2 秒で上げる
out.fade_to(stage_id, 0.5, Duration::from_millis(500))?;                    // 会話の間は半分に
```

| メソッド | 内容 |
| --- | --- |
| `Output::open_default()` | 既定の出力デバイスを開く。`Output` を落とす（drop）と音が止まる |
| `Output::open(&OutputOptions::default().with_buffer_frames(Some(256)))` | 出力のバッファの大きさを指定して開く（[スマートフォン・Bevy で使う](#スマートフォンbevy-で使う)）。`buffer_frames()` で頼んだ大きさを返す。`with_follow_default_device(false)` で、既定のデバイスの変化に追従しない（使えなくなったときだけ開き直す）。`with_sample_rate(Some(44100))` で鳴らすサンプルレートを決める（既定はデバイスのレート） |
| `output::devices()` / `Output::open_device("名前か識別子", &opts)` | 出力デバイスの一覧（名前・識別子・既定か・既定のレートとチャンネル数）／名前か識別子で選んだデバイスを開く。選んだデバイスは既定のデバイスが変わっても付いていかず、使えなくなったら戻るまで開き直しをやり直す |
| `device_changes()` | 出力デバイスを開き直した回数（既定のデバイスが変わった・使えなくなったとき） |
| `is_connected()` / `take_error()` | いま出力デバイスに音を出しているか / 開き直しに失敗したときのエラー（開けるまで自動でやり直すので、知らせ方は使う側が決める） |
| `play(song)` | 1回鳴らす。終わったら自動で取り除く |
| `play_looped(song)` | ループ再生（止めるまで） |
| `play_player(player)` | 設定済みの `Player` を鳴らす（ソロ、範囲、ループ回数の上限、独自音源など） |
| `play_with(player, PlayOptions::default().with_bus(…).with_fade_in(…).with_lookahead(…))` | バス・フェードイン・先読みを選んで鳴らす（[ゲームの BGM と効果音](#ゲームの-bgm-と効果音)） |
| `play_clip(&clip, ClipOptions::default().with_volume(…).with_rate(…).with_pan(…).with_bus(…).with_looping(…))` | 作っておいた音（クリップ）を鳴らす。`stop_clip(id, fade)`・`set_clip_volume(id, v, fade)` |
| `set_bus_volume(bus, v, fade)` / `pause_bus(bus, fade)` / `resume_bus(bus, fade)` / `stop_bus(bus, fade)` | バスの曲とクリップをまとめて操作する |
| `switch(from, player, SwitchOptions::default().with_fade(…).with_at(…).with_lookahead(…))` | 曲をクロスフェードで切り替える。`with_at(SwitchAt::NextBar)` で次の小節の頭から |
| `set_lookahead(id, d)` / `lookahead(id)` / `lookahead_underruns(id)` | 先読みの長さを変える / いま溜まっている長さ（操作が聞こえるまでの遅れ） / 溜めた音が尽きた回数 |
| `send(id, command)` | 鳴っている曲に `Command` を送る |
| `route_out(id, "名前", Some(bus))` | 曲の出口（MML の `#out 名前`）をバスへ出す。`None` で曲の全体へ戻す（[曲の出口をバスへ出す](#曲の出口をバスへ出す)） |
| `stop(id)` / `stop_all()` | 止めて取り除く |
| `fade_to(id, volume, duration)` | 曲ごとの音量を、`duration` かけて直線で変える（`Duration::ZERO` ならすぐ）。`Command::SetVolume` とは別に掛け合わさる |
| `fade_out_and_stop(id, duration)` | 無音まで下げてから止めて取り除く（BGM の終わり、曲の切り替え） |
| `play_looped_with_fade_in(song, duration)` / `play_player_with_fade_in(player, duration)` | 無音から上げながら鳴らし始める |
| `set_master_volume(v)` | 全体の音量 |
| `set_master_limiter(on)` | 最後のリミッターを掛けるか（既定は掛ける。下の注） |
| `set_output_eq(settings)` | 出力の EQ（[出力の EQ](#出力の-eq)） |
| `is_playing(id)` / `active_count()` | 鳴っているか / 鳴っている数 |
| `sample_rate()` / `channels()` | デバイスの設定 |

- 同時に鳴らせる曲は 32 まで（`pikopiko::mixer::MAX_SOUNDS`）。超えると `MixerError::TooManySounds`。クリップは別に 64 本まで（`MAX_CLIPS`）。
- `play`・`play_looped` は、曲が選んだ音源（`va` など機能で入れた音源も）で鳴らす。
- どのメソッドもブロックしない。コマンドのキューがいっぱいなら `MixerError::QueueFull` を返す。
- `play_player` に渡す `Player` は、`out.sample_rate()` で作ること。
- フェードは曲ごとに 1 フレームずつ直線で音量を変える（オーディオスレッドでの確保はない）。フェードの途中で別のフェードを送ると、その時点の音量から始め直す。
- 全部の曲とクリップを混ぜた後に、先読みつきのリミッター（上限 0.95）を 1 回だけ掛ける。鳴らす曲の側のリミッターは外す（曲ごとに下げた音を足すと結局また上限を超え、先読みの遅れも重なるため）。音はリミッターの先読みの分（`pikopiko::mixer::limiter_latency_frames`、48kHz で 2 ミリ秒）だけ遅れて出る。出す先（ゲームエンジンなど）がリミッターを持つときは `set_master_limiter(false)` で外せる（±1 に収めるだけになる）。曲を 1 つだけ鳴らす `Player`・書き出し・kira では、今まで通り曲のリミッターが掛かる。

### ゲームの BGM と効果音

ゲームでは、BGM（MML の曲）と効果音を同じミキサー・同じ出力で混ぜる。出力を 2 本開くと、2 つの時計がずれる・ダッキングの時間が合わない・デバイスの切り替えに 2 回追従することになるので、1 本にまとめる。

```rust
use std::time::Duration;
use pikopiko::mixer::{BusId, Clip, ClipOptions, PlayOptions, SwitchAt, SwitchOptions};
use pikopiko::output::Output;

// バスの番号に意味を付ける（8 本、0 が既定）
const MUSIC: BusId = BusId(1);
const SFX: BusId = BusId(2);

let mut out = Output::open_default()?;
let rate = out.sample_rate();

// 効果音：ロード時に音にしておき（クリップ）、鳴らすときは読んで足すだけ
let shot = Clip::render(&pikopiko::compile("#synth sfx-hd\n…").unwrap(), rate);
out.play_clip(&shot, ClipOptions::default().with_bus(SFX).with_rate(1.12).with_pan(-0.3).with_volume(0.8))?;

// BGM：先読みして鳴らす（重い音源の曲でも途切れにくい）
let mut p = pikopiko::synth::player(stage.clone(), rate);
p.handle(pikopiko::Command::SetLooping(true));
let bgm = out.play_with(p, PlayOptions::default().with_bus(MUSIC).with_lookahead(Duration::from_millis(200)))?;

// ダッキング：BGM のバスだけを下げる（すぐ効く）
out.set_bus_volume(MUSIC, 0.5, Duration::from_millis(300))?;
// ポーズ：BGM を止めて位置を保つ
out.pause_bus(MUSIC, Duration::from_millis(100))?;
out.resume_bus(MUSIC, Duration::from_millis(100))?;

// ボス戦の曲へ、次の小節の頭で 1 秒のクロスフェード
let mut boss_p = pikopiko::synth::player(boss.clone(), rate);
boss_p.handle(pikopiko::Command::SetLooping(true));
let boss_id = out.switch(
    bgm,
    boss_p,
    SwitchOptions::default()
        .with_fade(Duration::from_secs(1))
        .with_at(SwitchAt::NextBar)
        .with_lookahead(Duration::from_millis(200)),
)?;
```

**クリップ**（`Clip`）は、作っておいたステレオの音。`Clip::render(&song, rate)` で MML の曲から作るか、`Clip::new(frames, rate)` で自分の音から作る。鳴らすときは音を作らず、音量・再生速度（音程も変わる）・定位（`va` の `%pan` と同じ等パワー。広がりの成分はバランス方式）をかけて足すだけなので軽い。遅れは出力のバッファの分だけ。複製は中身を写さない（`Arc`）。同時に 64 本まで鳴り、満杯で鳴らすと、同じバスのいちばん古いクリップを 2ms で消して入れ替える。

**効果音を MML のまま鳴らす**こともできる（音色をその場で変えたいとき）。`play_with` で先読みせずに鳴らすと、遅れはクリップと同じで、`Command` もすぐ効く。音を作る負荷は音源しだいなので、`sfx`・`sfx-hd`・内蔵音源向き。重い音源の曲をいくつも重ねると処理が間に合わなくなることがあるので、頻繁に鳴らす音はクリップにする。曲の枠（32）は BGM と分け合う。

**声の上限と鳴らし直し**：MML のまま鳴らす効果音は、`PlayOptions` で一般的なゲームのオーディオエンジンと同じ管理を任せられる。使う側が id の表を持って毎フレーム掃除する必要はない。

```rust
use pikopiko::mixer::{GroupId, PlayOptions};

const STEPS: GroupId = GroupId(1);   // グループの番号に意味を付ける（バスと同じく名前はない）
let opts = PlayOptions::default()
    .with_bus(SFX)
    .with_group(STEPS, 4)            // 足音は 4 声まで。超えたらいちばん古いものを止める
    .with_restart(JUMP_KEY);         // 同じ印の効果音が鳴っていれば、止めて頭から鳴らし直す
out.play_with(pikopiko::synth::player(jump.clone(), rate), opts)?;
```

- 上限（`with_group(グループ, 数)`）は、同じグループで鳴っている曲の数で数える。0 なら上限なし。止めている途中のもの（フェードで下げている間）は数えない。
- 鳴らし直しの印（`with_restart(印)`）は、同じグループ（グループなしどうしも同じとみなす）で同じ印の曲を止める。印の値は使う側が決める（効果音の番号など）。名前で付けるときは `with_restart_name("jump")`（名前の 64 ビットの FNV-1a。`restart_key("jump")` と同じ値で、版や環境によらず変わらない）。
- 止めるときは 5 ミリ秒のフェードで下げる（プチッという音を防ぐ。`with_steal_fade` で変えられ、0 ならすぐ止める）。下げきるまでは曲の枠を使うので、グループの上限の和は 32 より小さくしておく。

**バス**は 8 本（`MAX_BUSES`）。曲もクリップも、鳴らすときにバスを 1 本選ぶ（既定は `BusId::MAIN`）。バスの音量は、曲ごと・クリップごと・全体の音量と掛け合わさる。一時停止したバスは、下げきったところで中の曲もクリップも進まなくなり、再開すると続きから鳴る。

**先読み**（`PlayOptions::lookahead`）は、曲を別のスレッドで少し先まで作って溜めておく仕組み。オーディオスレッドは溜めた音を読むだけになるので、重い音源（`va` など）のまれに重い瞬間を、溜めた分で吸収できる。

- 長さは曲ごとに決める（既定 0 は先読みしない。上限 2 秒（`MAX_LOOKAHEAD`）。最短は 50 ms（`MIN_LOOKAHEAD`）と出力の遅れの 2 倍の長いほうで、短い値はそこまで引き上げる。短すぎると補充が間に合わずに尽き、曲が遅れるため。目安は 100〜200 ms）。先読みするかは鳴らし始めに決まり、途中で変えられるのは長さだけ（`set_lookahead`）。
- 先読みしている曲への `Command`（テンポ・シーク・ミュートなど）は、溜めた分だけ遅れて聞こえる。いまの遅れは `lookahead(id)` で読める。遅れを見込んで早めに送るか、遅れてはいけない曲は先読みを短く（または先読みせずに）鳴らす。
- 曲ごとの音量・フェード・バスの操作は、混ぜるときにかけるので遅れない（ダッキングやポーズはすぐ効く）。
- 再生位置（`position`）と通知（`poll_notice`）は、先読みしていても、いま聞こえている音に合わせる。拍の時計がずれない。発音の状態（`track_activity`）は先読みしている曲では読めない（0 トラック）。
- 溜めた音が尽きると、その曲だけがその間無音になる。回数は `lookahead_underruns(id)` で読めるので、増えるようなら長くする。
- 先読みのスレッドは、先読みする曲を最初に鳴らしたときにミキサーに 1 本立つ。

- 動く例：`cargo run -p pikopiko --release --example mixer_game --features output,va`（`va` の BGM を先読みで鳴らし、効果音のクリップ・ダッキング・一時停止・次の小節での切り替え・テンポの変更を対話で試す。鳴らしたまま既定の出力デバイスを切り替えると、開き直して鳴り続ける）。

#### 曲の出口をバスへ出す

曲の一部（ドラムだけ・声だけなど）をゲーム側のバスで扱いたいときは、曲に**出口**（`#out 名前`）を書き、鳴らす側で `route_out` でバスへつなぐ。曲は出口の名前を書くだけで、どのバスへ出すかはゲームが決める。

```text
#synth va
#out drums %comp=60
A t140 @5 %out=drums o2 l4 c c c c
B t140 @6 %out=drums r4 c r4 c
C t140 @1 o4 l2 e g
```

```rust
const DRUMS: BusId = BusId(3);
let id = out.play_looped(song.clone())?;
out.route_out(id, "drums", Some(DRUMS))?;      // 鳴らし始めた直後に呼べば、最初の音から DRUMS で鳴る
out.pause_bus(DRUMS, Duration::from_millis(100))?; // ドラムだけ止める（曲は進み続ける）
out.route_out(id, "drums", None)?;             // 曲の全体へ戻す
```

- 出口の書き方は `#bus` と同じで、トラックからは `%out=名前` で送る（文法仕様の 3.20）。つながなければ `#bus` と同じ音になる。
- つないだ出口の音は、曲の全体の仕上げ（マスターのエフェクト）を通らずにバスへ出る。曲の全体の音量（`%master`）と曲ごとの音量（`fade_to`）は掛かる。リバーブなどへの送りは曲のバスで鳴る。
- 一時停止したバスへ出した出口の音は鳴らないが、曲は曲のバスで進み続ける（出口だけを止めても、曲の位置はずれない）。
- 先読みしている曲では、出口の音が分かれるのは溜めた分だけ遅れる（それまでは曲のバスで鳴る）。鳴らし始めた直後につなげば遅れない。
- 出口は 1 曲に 8 個まで。曲にない名前は `MixerError::NoSuchOut`。ミキサーを使わずに `Player` だけで扱うときは `Player::route_out(番号, true)` と `Player::render_outs(main, outs)`（出口の番号は `Song::out_index("名前")`）。

**曲の切り替え**（`switch`）は、鳴っている曲から次の曲へクロスフェードする。次の曲は前の曲と同じバスで鳴る。`SwitchAt::NextBar` なら、前の曲の次の小節の頭（拍子 `#meter` で、曲の頭から数える）で鳴らし始める。判定はオーディオスレッドで行うので、ゲームのフレームの遅れに左右されない。曲の終わり・ループで戻る位置も区切りとみなす。先読みする曲どうしでは、512 フレームほどずれることがある。

### 出力デバイスなしで鳴らす（独自の出力・Wasm・ゲームのループ）

ゲームエンジンが自分で音声出力を持っているとき、ブラウザ（Wasm）で AudioWorklet から音を引くとき、ゲームのループで音を作るときは、デバイスを開かないミキサーだけを使う。`mixer` 機能だけで使え（`output` 機能を入れなければ cpal にも依存しない）、`wasm32-unknown-unknown` でも組み立てられる。

```toml
pikopiko = { version = "…", default-features = false, features = ["mixer", "fm4", "sfx"] }
```

```rust
let (mut handle, mut mixer) = pikopiko::mixer::mixer(48_000);
// handle: 鳴らす側で持つ。play / play_with / send / stop・バス・声の上限は Output と同じ
// mixer:  音を引く側で持ち、欲しい長さで呼ぶ
mixer.process_interleaved(out_buffer, channels);  // または process_stereo(&mut [[f32; 2]])
```

- `Mixer::process_*` はメモリの確保も解放もしない。鳴り終わった曲は `handle` 側へ戻され、`handle` のメソッドを呼んだとき（または `collect_garbage()`）に解放される。
- **スレッドが 1 本なら**、`handle` と `mixer` を同じ場所に持ってよい（ゲームの状態の中に両方を置き、毎フレーム `handle` で鳴らしてから `mixer` で 1 フレーム分の音を引く。60fps・48kHz なら 800 フレーム）。オーディオスレッドがあるなら、`mixer` だけをそちらへ移す。
- 先読み（`with_lookahead`）はスレッドを立てるので、スレッドのない環境（ブラウザの Wasm など）では使わない。
- 出力デバイスで鳴らす `Output` は `MixerHandle` に `Deref` する。鳴らす側のコードを `&mut MixerHandle` を受け取る形で書けば、デスクトップ（`&mut *output`）と Web（`&mut handle`）で同じコードを使え、混ぜ方・最後のリミッター・声の上限も同じになる。

```rust
use pikopiko::mixer::{MixerHandle, PlayOptions};

fn play_sfx(h: &mut MixerHandle, song: &std::sync::Arc<pikopiko::Song>, key: u64) {
    let p = pikopiko::synth::player(song.clone(), h.sample_rate());
    let _ = h.play_with(p, PlayOptions::default().with_restart(key));
}

play_sfx(&mut *output, &jump, 1);  // デスクトップ（output 機能）
play_sfx(&mut handle, &jump, 1);   // Web・独自の出力（mixer 機能）
```

### 自分の wasm から AudioWorklet で鳴らす

ゲームのランタイムと一緒に pikopiko を自分の wasm に組み込むときの形。JavaScript から MML を鳴らすだけなら、組み立て済みの層 `pikopiko-wasm` と、その `js/pikopiko-worklet.js`（AudioWorklet の中で翻訳して鳴らす例）を使う。

ゲームとミキサーはメインスレッド（または Worker）に置き、AudioWorklet は作った音を受け取って 128 フレームずつ鳴らすだけにする。worklet は別のスレッドなので、ミキサーの `handle` と `mixer` を分けて持つことはできない（wasm のメモリを共有するスレッドの組み立てが要る）。作った音は待ち行列 `FrameRing`（この節の終わりに説明）に溜めておき、worklet へ `postMessage` か `SharedArrayBuffer` で渡す。どちらも Chrome・Firefox・Safari の WebKit で、4 秒鳴らして音切れのないことを確かめた（Firefox では最初の 1 回だけ、鳴らし始めに 1 ブロックの音切れがあった。気になるときは溜める量を増やす）。

Rust の側（`mixer` 機能、`wasm-bindgen` で JS に出す）：

```rust
use pikopiko::mixer::{mixer, FrameRing, Mixer, MixerHandle};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Game { handle: MixerHandle, mixer: Mixer, ring: FrameRing }

#[wasm_bindgen]
impl Game {
    #[wasm_bindgen(constructor)]
    pub fn new(sample_rate: u32) -> Game {
        let (handle, mixer) = mixer(sample_rate);
        Game { handle, mixer, ring: FrameRing::new(8_192) }
    }
    /// ゲームのループで毎回呼ぶ：handle で鳴らしてから、溜まっている量を lead フレームに保つ
    pub fn tick(&mut self, lead: usize) {
        self.handle.collect_garbage();
        self.ring.top_up(&mut self.mixer, lead);
    }
    /// 溜まった音を左右別に取り出す（足りない分は無音。取り出せた数を返す）
    pub fn pop(&mut self, left: &mut [f32], right: &mut [f32]) -> usize {
        self.ring.pop_planar(left, right)
    }
    pub fn buffered(&self) -> usize { self.ring.len() }
}
```

**`postMessage` の形**（特別な設定が要らない）：worklet は受け取った塊を並べて鳴らし、残りが少なくなったら足りない量を頼む。メインスレッドは頼まれた量を待ち行列から取り出して送る（音はゲームのループで作り終えているので、返事はすぐ出せる）。

```js
// queue-worklet.js
const LOW = 1024, HIGH = 2048; // 残りが LOW を切ったら HIGH まで頼む（48kHz で約 21ms・43ms）
class Queue extends AudioWorkletProcessor {
  constructor() {
    super();
    this.q = []; this.off = 0; this.queued = 0; this.asked = false;
    this.port.onmessage = (e) => {
      this.q.push([e.data.l, e.data.r]); this.queued += e.data.l.length; this.asked = false;
    };
  }
  process(_in, outputs) {
    const [L, R] = outputs[0];
    let i = 0;
    while (i < L.length && this.q.length) {
      const [l, r] = this.q[0];
      const n = Math.min(L.length - i, l.length - this.off);
      L.set(l.subarray(this.off, this.off + n), i);
      R.set(r.subarray(this.off, this.off + n), i);
      i += n; this.off += n; this.queued -= n;
      if (this.off === l.length) { this.q.shift(); this.off = 0; }
    }
    L.fill(0, i); R.fill(0, i); // 足りなければ無音（音切れ）
    if (this.queued < LOW && !this.asked) {
      this.port.postMessage({ need: HIGH - this.queued });
      this.asked = true;
    }
    return true;
  }
}
registerProcessor("queue", Queue);
```

```js
// メインスレッド
const ctx = new AudioContext();
const game = new Game(ctx.sampleRate);
await ctx.audioWorklet.addModule("queue-worklet.js");
const node = new AudioWorkletNode(ctx, "queue", { outputChannelCount: [2] });
node.port.onmessage = (e) => {
  const l = new Float32Array(e.data.need), r = new Float32Array(e.data.need);
  game.pop(l, r);
  node.port.postMessage({ l, r }, [l.buffer, r.buffer]); // 写さずに渡す
};
node.connect(ctx.destination);
function frame() { /* ゲームを進める・効果音を鳴らす */ game.tick(2048); requestAnimationFrame(frame); }
requestAnimationFrame(frame);
// 利用者の操作（クリックなど）の中で ctx.resume() を呼ぶ
```

**`SharedArrayBuffer` の形**（メッセージを使わず、メインスレッドが書いて worklet が読む）：ページを `Cross-Origin-Opener-Policy: same-origin` と `Cross-Origin-Embedder-Policy: require-corp` で配る（`crossOriginIsolated` が真のときだけ使える）。

```js
// sab-worklet.js
class Sab extends AudioWorkletProcessor {
  constructor(opts) {
    super();
    const { sab, capacity } = opts.processorOptions;
    this.idx = new Uint32Array(sab, 0, 2); // [書いた数, 読んだ数]。増える一方で、差が溜まっている量
    this.l = new Float32Array(sab, 8, capacity);
    this.r = new Float32Array(sab, 8 + 4 * capacity, capacity);
    this.cap = capacity;
  }
  process(_in, outputs) {
    const [L, R] = outputs[0];
    const w = Atomics.load(this.idx, 0), rd = Atomics.load(this.idx, 1);
    const n = Math.min(L.length, (w - rd) >>> 0);
    for (let i = 0; i < n; i++) { const k = (rd + i) % this.cap; L[i] = this.l[k]; R[i] = this.r[k]; }
    L.fill(0, n); R.fill(0, n);
    Atomics.store(this.idx, 1, (rd + n) >>> 0);
    return true;
  }
}
registerProcessor("sab", Sab);
```

```js
// メインスレッド
const CAP = 8192, LEAD = 2048;
const sab = new SharedArrayBuffer(8 + 8 * CAP);
const idx = new Uint32Array(sab, 0, 2);
const L = new Float32Array(sab, 8, CAP), R = new Float32Array(sab, 8 + 4 * CAP, CAP);
await ctx.audioWorklet.addModule("sab-worklet.js");
const node = new AudioWorkletNode(ctx, "sab", {
  outputChannelCount: [2], processorOptions: { sab, capacity: CAP },
});
node.connect(ctx.destination);
const tl = new Float32Array(CAP), tr = new Float32Array(CAP);
function frame() {
  game.tick(LEAD);
  const w = Atomics.load(idx, 0), rd = Atomics.load(idx, 1);
  const n = Math.min(LEAD - Math.min((w - rd) >>> 0, LEAD), game.buffered());
  if (n > 0) {
    game.pop(tl.subarray(0, n), tr.subarray(0, n));
    for (let i = 0; i < n; i++) { const k = (w + i) % CAP; L[k] = tl[i]; R[k] = tr[i]; }
    Atomics.store(idx, 0, (w + n) >>> 0);
  }
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
```

- `pikopiko::mixer::FrameRing` は、作るとき（`FrameRing::new(フレーム数)`）に 1 回だけ確保し、`top_up`・`fill_from`・`push`・`pop_planar`・`pop_interleaved` は確保しない。足りないときは残りを無音で埋め、取り出せた数を返す（音切れを数えられる）。スレッドをまたいで共有する仕組みは持たない（またぐのは JS の側）。
- 溜める量（上の `2048`）が鳴るまでの遅れになる。メインスレッドが詰まる時間より長くしておけば音は途切れない（48kHz で 2,048 フレームは約 43ms）。タブが裏に回ると `requestAnimationFrame` が止まるので、鳴らし続けたいときは `setInterval` か Worker でも `tick` を呼ぶ。
- 一時停止して古い音を捨てたいときは `FrameRing::clear` を呼ぶ（worklet の側に溜まった分も捨てる）。
- AudioWorklet の中では、動的な `import()`・`fetch`・`TextDecoder`・`TextEncoder` が使えない。worklet の中で wasm-bindgen の glue を読むときは、静的な `import` にし、glue より先に `TextDecoder` の代わりを置く（`pikopiko-wasm` の `js/pikopiko-text-shim.js`）。wasm はメインスレッドで `WebAssembly.Module` にしてから送る。上の 2 つの形は worklet で wasm を動かさないので、この制約に当たらない。

### 出力の EQ

曲（MML）は変えずに、鳴らす機器に合わせて音の帯域を整える。再生機器の音質のつまみ（低音・高音）にあたる。全部の曲を混ぜた後にかかり、順番は「曲を混ぜる → EQ → 全体の音量 → リミッター → ±1 に収める」。既定は何もしない。

```rust
use pikopiko::runtime::output::{profile, Band, EqSettings};

// よく使う補正を選ぶ
let eq = EqSettings::new(profile::SMALL_SPEAKER, out.sample_rate()).unwrap();
out.set_output_eq(eq)?;

// 自分でバンドを並べる（最大 6 個、書いた順に通る）
let eq = EqSettings::new(
    &[
        Band::LowCut { hz: 40.0, q: 0.707 },
        Band::HighShelf { hz: 8_000.0, gain_db: -3.0 },
    ],
    out.sample_rate(),
)
.unwrap();
out.set_output_eq(eq)?;

// 外す
out.set_output_eq(EqSettings::flat(out.sample_rate()))?;
```

| 用意してある補正（`profile`） | 内容 |
| --- | --- |
| `SMALL_SPEAKER` | 150Hz より下を削る。スマートフォン・携帯ゲーム機のスピーカーでは鳴らない低音に音量の余裕を使わず、割れやびりつきを減らす |
| `SUBSONIC` | 30Hz より下（聞こえない超低音）だけを削る |
| `FAMICOM` | ファミコンの本体の出力回路を模す（約 90Hz・約 440Hz の 1 次のハイパスと、約 14kHz の 1 次のローパス） |

| バンド（`Band`） | 内容 |
| --- | --- |
| `LowCut1 { hz }` / `LowCut { hz, q }` | 低い音を削る（1 次は 1 オクターブで 6dB、2 次は 12dB。`hz` は -3dB の点） |
| `HighCut1 { hz }` / `HighCut { hz, q }` | 高い音を削る |
| `LowShelf { hz, gain_db }` / `HighShelf { hz, gain_db }` | 低い音・高い音をまとめて増減する（`hz` で増減が半分） |
| `Peak { hz, gain_db, q }` | `hz` を中心に山か谷を作る |

- 周波数は 10Hz〜サンプルレートの 0.45 倍、Q は 0.1〜18、増減は ±24dB に収めて使う。NaN を含むバンドは何もしない。バンドが 6 個より多いと `EqSettings::new` が `None` を返す。
- `EqSettings` は出力のサンプルレートで作る（違うと `MixerError::SampleRateMismatch`）。係数の計算は `EqSettings::new` で済むので、オーディオスレッドでは差し替えるだけで確保しない。
- EQ で持ち上げた分だけ音は大きくなる（割れは防がない）。持ち上げるときは全体の音量を下げる。
- 差し替えたときに係数が大きく変わると、小さなプチッという音が出ることがある。曲の切れ目など目立たないところで差し替える。
- `EqSettings::gain_db_at(hz)` で、鳴らさずに設定の形（その周波数での増減）を確かめられる。
- kira で鳴らすときは `PikoSoundData::set_output_eq`・`PikoSoundHandle::set_output_eq`（[kira で鳴らす](#kira-で鳴らすkira-機能)）。
- `Player` を直接鳴らすなど、自分で出力を扱うときは `output-eq` 機能を入れ、`pikopiko::runtime::output::OutputEq` を出力の最後に置く（[マイコン・Wasm で鳴らす](08-embedded.md#出力の-eqランタイム)と同じ使い方）。`mixer`・`output`・`kira` 機能は `output-eq` を自分で入れる。
- 書き出す WAV で補正の後の音を確かめるには、CLI の `render --eq`・MCP の `render_mml` の `eq`（[CLI](09-cli.md)）。

### BGM のループ

曲の中にループ点 `*` を書き（[spec.md 3.6](../spec.md#36-ループ点)）、再生側でループを有効にする。

```text
A t140 o4 l8 c e g >c< * [d f a >d<]2 [e g b >e<]2
B o3 l2 c * d e f e
```

- `play_looped` か `Command::SetLooping(true)` で、終わりまで来たら `*` の位置へ戻る（`*` がなければ頭へ）。
- `Command::SetLoopLimit(Some(n))` で、戻る回数に上限を付けられる。`Player::loops_done()` で戻った回数が分かる。
- 試聴やWAV書き出しには `render_to_vec_looped(&song, sample_rate, n)`（イントロ + ループ部を n+1 回）。
- 曲の終わりはいちばん長いトラックの終わりで、全トラックがそろって `*` へ戻る。短いトラックは戻るまで黙るので、ループ点のある曲では警告 W0107 になる（メッセージに、そろえるために足す休符が出る）。わざと短くしたのでなければ、休符でそろえる。

### kira で鳴らす（kira 機能）

ゲームですでに [kira](https://crates.io/crates/kira) を使っているなら、pikopiko の曲を kira のサウンドとして鳴らせる。ミキシング、フェード、トラックの音量、エフェクトは kira に任せる。

```toml
[dependencies]
pikopiko = { version = "0.4", features = ["kira"] }
kira = "0.12"   # pikopiko の kira 機能と同じ版（pikopiko::player::kira::kira でも使える）
```

```rust
use std::sync::Arc;
use kira::{AudioManager, AudioManagerSettings, DefaultBackend, Decibels, Tween};
use pikopiko::player::kira::{static_sound_data, PikoSoundData};

let mut manager = AudioManager::<DefaultBackend>::new(AudioManagerSettings::default())?;

// BGM：リアルタイムに生成しながら鳴らす
let bgm = Arc::new(pikopiko::compile(include_str!("bgm.mml")).unwrap());
let mut handle = manager.play(PikoSoundData::new(bgm).looping(true))?;

// 効果音：ロード時に事前レンダリングして StaticSoundData にする
let jump = static_sound_data(&pikopiko::compile("A t240 @1 o5 l32 c e g >c").unwrap(), 48_000);
manager.play(jump.clone())?;
manager.play(jump.reverse(true))?;            // kira の機能がそのまま使える

handle.set_tempo_scale(1.2).unwrap();         // pikopiko の操作
handle.set_mute(2, true).unwrap();            // パートを消す
handle.set_volume(Decibels(-6.0), Tween::default());   // kira の操作
handle.stop(Tween { duration: std::time::Duration::from_secs(2), ..Tween::default() });
```

| `PikoSoundData` | 内容 |
| --- | --- |
| `new(song)` | 曲の内蔵音源で、48000 Hz で `Player` を動かす |
| `with_sample_rate(song, レート)` | `Player` のレート。kira の出力と同じにすると補間しない |
| `from_player(player)` | 設定済みの `Player`（独自音源、シーク、ソロなど）で鳴らす |
| `.looping(bool)` / `.loop_limit(Option<u32>)` | ループ点 `*` へ戻るか / 戻る回数の上限 |
| `.volume(値)` / `.panning(値)` / `.fade_in_tween(tween)` | kira の音量・パン（`Value` なのでモジュレータも使える）・フェードイン |
| `set_output_eq(EqSettings)` / `sample_rate()` | 出力の EQ（[出力の EQ](#出力の-eq)。`sample_rate()` のレートで作る） |

| `PikoSoundHandle` | 内容 |
| --- | --- |
| `pause(tween)` / `resume(tween)` / `stop(tween)` | フェードつきの一時停止・再開・停止（kira と同じ。`stop` したサウンドは取り除かれる） |
| `set_volume(値, tween)` / `set_panning(値, tween)` | 音量・パン |
| `seek(tick)` / `set_tempo_scale(倍率)` / `set_looping(bool)` / `set_loop_limit(n)` | 位置・テンポ倍率・ループ |
| `set_mute(トラック, bool)` / `set_solo(トラック)` / `set_range(開始, 終わり)` | パートの切り替え、範囲再生 |
| `send(Command)` | ほかの `pikopiko::Command` をそのまま送る |
| `set_output_eq(EqSettings)` / `sample_rate()` | 出力の EQ を差し替える（最後に送った設定だけが届く） |
| `state()` / `position()` / `loops_done()` | 再生状態（kira の `PlaybackState`）・位置（tick）・ループした回数 |

- pikopiko の操作（`send` とその近道）は長さ 64 のキューで送る。満杯なら `Err(Command)` が返る。
- 曲が最後まで鳴るか `stop` のフェードが終わると、kira がサウンドを取り除く。ループ再生中は終わらない。
- `Player` のレートと kira の出力のレートが違うときは線形補間で合わせる。同じなら補間なしで、ミキサー（`pikopiko::mixer`）や `render_to_vec` と同じ音になる。
- `process` の中ではメモリ確保をしない。ハンドルの操作もブロックしない。
- 出力の EQ は `Player` の出力（`Player` のレート）にかかり、補間・音量・パンの前。ミキサーやランタイムと同じ係数なので、用意した補正（`FAMICOM` など）が同じ音になる。`Player` のレートと違うレートで作った設定は受け付けない（`false` を返す）。補間のために 2 フレーム先読みしているので、差し替えは 2 フレーム遅れて効く。kira のトラックの EQ（`EqFilterBuilder`）で整えてもよい。
- 再生中のソース位置（`sounding_spans`）、kira のクロックに合わせた開始（`StartTime`）、`playback_rate` は未対応。速さは `set_tempo_scale` で変える。
- 動く例：`cargo run -p pikopiko --example kira_play --features kira,output`（BGM、効果音、テンポ変更、ミュート、一時停止、フェードアウト）。

| どちらを使うか | |
| --- | --- |
| `output` 機能（`pikopiko::mixer`・`pikopiko::output`） | 依存を最小にしたい。pikopiko だけで BGM と効果音を混ぜたい。再生中のソース位置が欲しい（エディタなど） |
| `kira` 機能（`pikopiko::player::kira`） | すでに kira を使っている。フェード、トラック、エフェクト、空間音響を kira で扱いたい |

### スマートフォン・Bevy で使う

効果音は押した瞬間に鳴ってほしいので、音の遅れを小さくする。遅れはおおよそ「出力のバッファの大きさ ÷ サンプルレート」で決まる。

```rust
use pikopiko::output::{Output, OutputOptions};

// 256 フレーム（48 kHz で約 5ms）を頼む。OutputOptions::LOW_LATENCY と同じ
let mut out = Output::open(&OutputOptions::default().with_buffer_frames(Some(256)))?;
println!("{:?}", out.buffer_frames()); // Some(256)。デバイスの範囲の外なら範囲に収めた値
```

- `None`（既定）は OS の既定の大きさで、Android などでは大きめ（数十 ms）のことがある。小さすぎると処理が間に合わず音が途切れるので、128〜512 フレームの間で、実機で途切れない値を選ぶ。デバイスが受け付ける範囲を知らせていれば、その中に収めて頼む（`pikopiko::output::buffer_size`）。OS が別の大きさにすることもある。
- CLI でも `pikopiko play song.mml --buffer 256` で試せる。
- Android・iOS では、cpal がそれぞれの OS の音声 API（Android は AAudio）で鳴らす。ビルドの方法は cpal の説明に従う。実機での遅れ・負荷・聴感は実機で確かめる（CI では確かめていない）。
- 効果音は、ロード時に `compile` して `Arc<Song>` を持っておき、鳴らすときは `out.play(sfx.clone())` だけにする（解析をその場でしない）。`sfx`・`sfx-hd` 音源の効果音は [効果音音源（sfx・sfx-hd）](07-sfx.md)。

**Bevy で使う**：Bevy の音声（`bevy_audio`）を使わずに、`pikopiko::output::Output`（`output` 機能）をリソースとして持つ。`Output` は複数のスレッドから同時には触れない（`Sync` でない）ので、`NonSend` のリソースにする。

```rust
use std::sync::Arc;
use bevy::prelude::*;
use pikopiko::output::{Output, OutputOptions};

#[derive(Resource)]
struct Sounds { jump: Arc<pikopiko::Song>, bgm: Arc<pikopiko::Song> }

fn setup_audio(world: &mut World) {
    let out = Output::open(&OutputOptions::LOW_LATENCY).expect("音声出力を開けない");
    world.insert_non_send_resource(out);
    world.insert_resource(Sounds {
        jump: Arc::new(pikopiko::compile("A t240 @1 o5 l32 c e g >c").unwrap()),
        bgm: Arc::new(pikopiko::compile(include_str!("bgm.mml")).unwrap()),
    });
}

fn start_bgm(mut out: NonSendMut<Output>, sounds: Res<Sounds>) {
    let _ = out.play_looped(sounds.bgm.clone());
}

fn jump_sound(keys: Res<ButtonInput<KeyCode>>, mut out: NonSendMut<Output>, sounds: Res<Sounds>) {
    if keys.just_pressed(KeyCode::Space) {
        let _ = out.play(sounds.jump.clone());
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_systems(Startup, (setup_audio, start_bgm).chain())
        .add_systems(Update, jump_sound)
        .run();
}
```

- Bevy の `DefaultPlugins` の音声と一緒に使うと、デバイスを 2 つ開くことになる。pikopiko だけで鳴らすなら `bevy_audio` 機能を外す（`bevy = { version = "…", default-features = false, features = [...] }`）。
- kira で鳴らしているゲームなら、[kira で鳴らす（kira 機能）](#kira-で鳴らすkira-機能) の `kira` 機能を使う（遅れは kira の設定に従う）。
- この例は Bevy の版によって書き方（`ButtonInput` など）が変わる。pikopiko 側で使うのは `Output::open`・`play`・`play_looped`・`send` だけで、Bevy の版には依らない。
- BGM とたくさんの効果音を鳴らすゲームでは、効果音をクリップにし、BGM と効果音をバスに分ける（[ゲームの BGM と効果音](#ゲームの-bgm-と効果音)）。

## 効果音の割り込み・マーカー・通知

### 効果音の割り込み

本物の音源（AY は 3 チャンネル）では、効果音は BGM のチャンネルを**借りて**鳴らし、終わったら BGM に返す。`Player` はこれをそのまま行う。借りている間も BGM は進み、終わったらそのチャンネルに BGM の音色・パラメータ・鳴っていた音を戻す（のばしていた音はその場で鳴らし直す）。

```rust
use std::sync::Arc;
use pikopiko::{compile, Command, Player, SfxChannels};

let bgm = Arc::new(compile("#synth ay\nA t140 l8 * c e g >c<\nB o3 l2 c g\nC l4 e g e g").unwrap());
let mut player = Player::new(bgm, 48_000);
player.handle(Command::SetLooping(true));

// 効果音を登録する（BGM と同じ音源の曲。トラックは 4 本まで。ここでメモリを確保する）
let coin = player.register_sfx(&compile("#synth ay\nA t240 @0 o6 l16 b >e2").unwrap()).unwrap();
let boom = player.register_sfx(&compile("#synth ay\nA t200 @1 %noise=20 o3 l8 c c c").unwrap()).unwrap();

// 鳴らす（確保しない。オーディオスレッドへは Command で送れる）
player.handle(Command::PlaySfx { sfx: coin, channels: SfxChannels::AUTO, priority: 1, looping: false });
player.play_sfx(boom, SfxChannels::new(&[1]), 5, false).unwrap(); // B を借りる
```

- **借りるチャンネル**：`SfxChannels::AUTO` なら後ろのチャンネルから（3 チャンネルで 1 トラックの効果音なら C）。`SfxChannels::new(&[1, 2])` なら効果音のトラック 0 を B、トラック 1 を C に。
- **優先度**：借りたいチャンネルを別の効果音が使っていると、優先度が同じか高いときだけ取り替える。低ければ鳴らさず `SfxError::Busy`（通知 `SfxRejected`）。同じ効果音をもう一度鳴らすと頭から。同時に鳴らせる効果音は 4 つ。
- **効果音の鳴り始め**：借りたチャンネルの音を止め、音の高さのずれを 0 に、音色を効果音の曲の既定の音色に、BGM が書いたトラック単位のパラメータ（`%env` `%pan` など）を BGM が書く前の値に戻す。BGM の音色や設定は引き継がない。
- **返すとき**：効果音だけが書いたパラメータは、効果音が書く前の値に戻る（`#synth ay pan=abc` の C で効果音が `%pan=0` にしても、返すと右に戻る）。前の値は `Synth::param` で読む。独自の音源で `param` を実装していなければ、パラメータの既定値に戻す。
- **音源全体のパラメータ**（AY の `%env_shape` `%env_period` `%noise`）：効果音が書いたものは、効果音が鳴っている間は BGM が書いても効果音の値のまま。返すときに BGM の値（BGM が書いていなければ効果音の前の値）に戻る。
- **`looping: true`**：効果音の曲のループ点（なければ頭）へ戻って、`Command::StopSfx(id)` まで鳴らし続ける。
- 一時停止中は効果音も止まる。BGM が終わっても効果音は鳴り、鳴っている間は `is_finished()` が `false`。効果音が鳴っている間に BGM がシーク・ループしても、効果音は途切れない。
- ミュート・ソロ・テンポ倍率は BGM だけに効く。効果音は自分の曲のテンポで鳴る。
- 効果音は内部でイベント列バイナリにして鳴らす。和音など、バイナリにできない曲は登録できない（`SfxError::Encode`）。音源が違う曲も登録できない（`SfxError::SynthMismatch`）。
- **音源を束ねた BGM**（範囲つきの `#synth`。[音源を組み合わせる](05-synths.md#音源を組み合わせるpc)）：効果音は束の中の 1 つの音源の曲（範囲のない `#synth`）にし、その音源のトラックだけを借りる（メガドライブ型の BGM なら、FM の 1 チャンネルが黙って効果音が鳴る）。`SfxChannels::AUTO` はその音源の後ろのトラックから、番号で選ぶときは BGM のトラックの番号（0 = A）で、その音源のトラックだけを選べる（ほかは `SfxError::BadChannels`）。1 つの `Player` に登録する効果音は同じ音源にそろえる。同じ音源を 2 回束ねた BGM では、`register_sfx_on(&sfx, 音源の番号)` で借りる側を選ぶ（番号は `#synth` の行の順、0 から）。
- 効果音を BGM と別に重ねたいだけなら（PC で、チャンネル数の制約がいらないなら）、ミキサー（[ミキサーで鳴らす（output 機能）](#ミキサーで鳴らすoutput-機能)）や kira（[kira で鳴らす（kira 機能）](#kira-で鳴らすkira-機能)）で別の曲として鳴らせばよい。

### マーカーと拍子

```text
#meter 4/4
A t140 l4 @mark intro c e g e @mark verse c d e f g1 @mark boss [c e g >c<]4
B o3 l1 c c g g c c c c
```

- `@mark 名前` でトラックのその位置に名前を付ける（spec.md 3.15）。音には影響しない。1 つのトラックには同じ名前を 1 つだけ、ループ `[ ]` とマクロの中には書けない。
- 同じ名前を複数のトラックの同じ位置に書いてもよい（マーカーは 1 つのまま）。位置がずれていれば E0418 になるので、区間の頭がそろっているかの確認にも使える（[小節の確認](04-mml.md#小節の確認bar)）。
- `#meter 3/4` で拍子を決める（既定 4/4）。小節は曲の頭から数える。拍・小節に合わせた移動と通知に使う。
- `song.markers`（名前と tick）、`song.marker_index("boss")`、`song.meter`。`pikopiko info`（`--json` の `markers`・`meter`）と MCP の `describe_mml` にも出る。

### 移動と通知

```rust
use pikopiko::{Command, JumpAt, Notice, NoticeMask};

// ボス戦になったら、次の小節の頭で boss へ
let boss = player.song().marker_index("boss").unwrap();
player.handle(Command::JumpToMarker { marker: boss, at: JumpAt::Bar });

// 拍に合わせて画面を揺らす（拍と小節の通知は既定では出ない）
player.handle(Command::SetNotify(NoticeMask::DEFAULT | NoticeMask::BEAT));

// ゲームのフレームごとに読む
while let Some(n) = player.poll_notice() {
    match n {
        Notice::Beat { bar, beat } => { /* 拍 */ }
        Notice::Marker { index } => { /* マーカーを通った */ }
        Notice::SfxFinished(id) => { /* 効果音が終わった */ }
        _ => {}
    }
}
```

| `JumpAt` | 移る時 |
| --- | --- |
| `Now` | すぐ |
| `Beat` | 次の拍の頭 |
| `Bar` | 次の小節の頭 |
| `End` | 曲の終わり（ループで戻る代わりに） |

| `Notice` | 内容 | 既定で出すか |
| --- | --- | --- |
| `Marker { index }` | マーカーを通った（`song.markers[index]`） | 出す |
| `Bar(n)` / `Beat { bar, beat }` | 小節・拍の頭（0 始まり） | 出さない（`NoticeMask::BAR`・`BEAT`） |
| `Looped(n)` | ループで戻った（合計の回数） | 出す |
| `Jumped { marker }` | マーカーへ移った | 出す |
| `Transposed { track }` | 再生中の移調（`SetTranspose`）で音域の外に出た音を折り返した（移調を変えるたびに最初の 1 回だけ） | 出さない（`NoticeMask::TRANSPOSE`） |
| `Finished` | BGM が終わった | 出す |
| `SfxFinished(id)` / `SfxRejected(id)` | 効果音が終わった / 鳴らせなかった | 出す |

- 待っている移動は `Command::CancelJump` で取り消せる。もう一度送ると新しい方で置き換える。移動は再生範囲（`SetRange`）の中に収める。
- 通知は `Player` の中の 64 件のキューに入り、あふれたら古いものから捨てる。サンプル単位の時刻は持たない（そのブロックの中で起きた順）。
- **ミキサー**（`pikopiko::mixer`）：効果音は `play_player` の前に `Player::register_sfx` で登録しておき、`handle.play_sfx(id, sfx, SfxChannels::AUTO, 優先度)` で鳴らす。通知は `handle.poll_notice()`（曲の番号つき、`(SoundId, Notice)`）。
- **kira**（`pikopiko::player::kira`）：`PikoSoundData::register_sfx` で登録し、`handle.play_sfx(sfx, channels, 優先度)`。通知は `handle.poll_notice()`。

マイコン・Wasm のランタイムで同じ割り込みをするときは [効果音の割り込み（ランタイム）](08-embedded.md#効果音の割り込みランタイム) を参照。
