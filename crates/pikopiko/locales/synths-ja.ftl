# 内蔵の音源（basic・ay-3-8912・ym2149・buzzer）の説明（キーは `synth-<音源>`・`-tone-<番号>`・`-param-<名前>`・`-option-<名前>`・`-preset-<名前>`・`-library-<名前>`。
# pikopiko::synth::text_key）。build.rs（pikopiko-textgen）が表にして埋め込み、SynthSpec::description などが引く。
# どの言語も同じキーを持つ。

term-range = 〜
synth-basic = pikopiko 標準の音源。トラックごとに独立した単音のボイスを持ち、どのトラックでも5音色を使える
synth-basic-tone-0 = 矩形波（デューティ比 12.5%）
synth-basic-tone-1 = 矩形波（25%）
synth-basic-tone-2 = 矩形波（50%、既定）
synth-basic-tone-3 = 三角波（32段階）
synth-basic-tone-4 = ノイズ（15ビットLFSR。音の高さで細かさが変わる）
synth-basic-tone-5 = 波形メモリ（32 個。`@wave` で書き換える。最初は三角波）
synth-basic-param-pan = このトラックのパン位置。0 = 左、8 = 中央、16 = 右。変えた瞬間にノイズが出ることがある
synth-basic-param-alias = 1 = 帯域制限をやめ、波形をサンプルの時点で拾うだけの前の音にする（高い音で折り返しのざらつきが出る）。0（既定）は波形の段差を帯域制限して、実機の出力に近いすっきりした音にする
synth-ay-3-8912 = General Instrument AY-3-8910/8912 (PSG)。矩形波3ch、共有ノイズ、ハードウェアエンベロープ（16段階）
synth-ay-3-8912-tone-0 = 矩形波（トーンのみ、既定）
synth-ay-3-8912-tone-1 = ノイズのみ
synth-ay-3-8912-tone-2 = 矩形波 + ノイズ
synth-ay-3-8912-param-env = 1 でこのチャンネルの音量をハードウェアエンベロープに任せる（v は無視される）。音を鳴らすたびにエンベロープを頭から始める
synth-ay-3-8912-param-env_shape = エンベロープの形（レジスタ13）。0〜3 = 減衰して無音、4〜7 = 立ち上がって無音、8 = 減衰の繰り返し、9 = 減衰して無音、10 = 減衰と立ち上がりの往復、11 = 減衰して最大で保持、12 = 立ち上がりの繰り返し、13 = 立ち上がって最大で保持、14 = 立ち上がりと減衰の往復、15 = 立ち上がって無音
synth-ay-3-8912-param-env_period = エンベロープの周期（レジスタ11・12）。1周期 = 256 × 値 ÷ クロック 秒
synth-ay-3-8912-param-noise = ノイズの周期（レジスタ6）。小さいほど高い音。0 は 1 と同じ
synth-ay-3-8912-param-pan = このチャンネルのパン位置。0 = 左、8 = 中央、16 = 右。書くまでは #synth の pan オプションの位置（mono なら 8）。実機にはない拡張で、変えた瞬間にノイズが出ることがある
synth-ay-3-8912-param-alias = 1 = 帯域制限をやめ、波形をサンプルの時点で拾うだけの前の音にする（高い音で折り返しのざらつきが出る）。0（既定）は波形の段差を帯域制限して、実機の出力に近いすっきりした音にする
synth-ay-3-8912-option-clock = クロック周波数（Hz）。ZX Spectrum 128 = 1773400、MSX = 1789772、Amstrad CPC = 1000000
synth-ay-3-8912-option-pan = 各チャンネルの最初のパン位置。mono = 全チャンネル中央、abc = A左・B中央・C右、acb = A左・C中央・B右。%pan で個別に変えられる
synth-ym2149 = ヤマハ YM2149（AY-3-8910 互換）。エンベロープが32段階
synth-ym2149-tone-0 = 矩形波（トーンのみ、既定）
synth-ym2149-tone-1 = ノイズのみ
synth-ym2149-tone-2 = 矩形波 + ノイズ
synth-ym2149-param-env = 1 でこのチャンネルの音量をハードウェアエンベロープに任せる（v は無視される）。音を鳴らすたびにエンベロープを頭から始める
synth-ym2149-param-env_shape = エンベロープの形（レジスタ13）。0〜3 = 減衰して無音、4〜7 = 立ち上がって無音、8 = 減衰の繰り返し、9 = 減衰して無音、10 = 減衰と立ち上がりの往復、11 = 減衰して最大で保持、12 = 立ち上がりの繰り返し、13 = 立ち上がって最大で保持、14 = 立ち上がりと減衰の往復、15 = 立ち上がって無音
synth-ym2149-param-env_period = エンベロープの周期（レジスタ11・12）。1周期 = 256 × 値 ÷ クロック 秒
synth-ym2149-param-noise = ノイズの周期（レジスタ6）。小さいほど高い音。0 は 1 と同じ
synth-ym2149-param-pan = このチャンネルのパン位置。0 = 左、8 = 中央、16 = 右。書くまでは #synth の pan オプションの位置（mono なら 8）。実機にはない拡張で、変えた瞬間にノイズが出ることがある
synth-ym2149-param-alias = 1 = 帯域制限をやめ、波形をサンプルの時点で拾うだけの前の音にする（高い音で折り返しのざらつきが出る）。0（既定）は波形の段差を帯域制限して、実機の出力に近いすっきりした音にする
synth-ym2149-option-clock = クロック周波数（Hz）。Atari ST = 2000000
synth-ym2149-option-pan = 各チャンネルの最初のパン位置。mono = 全チャンネル中央、abc = A左・B中央・C右、acb = A左・C中央・B右。%pan で個別に変えられる
synth-buzzer = 圧電ブザー（パッシブ）を PWM の矩形波で鳴らす。同時に出せるのは 1 音で、複数のトラックは速いアルペジオで混ぜ、効果音は BGM より優先する
synth-buzzer-tone-0 = 矩形波（デューティ比 50%、既定）
synth-buzzer-tone-1 = 矩形波（25%）。ブザーでは音量より音色が変わる
synth-buzzer-tone-2 = 矩形波（12.5%）
synth-buzzer-param-alias = 1 = PC で鳴らす矩形波の帯域制限をやめ、サンプルの時点で拾うだけの前の音にする（高い音で折り返しのざらつきが出る）。0（既定）は段差を帯域制限して、実機のブザーに近いすっきりした音にする。マイコンの PWM の出力は変わらない
synth-buzzer-option-slot = 複数のトラックが鳴っているとき、1 本ずつ鳴らす長さ（ミリ秒）。短いほど和音らしく、長いほど分散和音らしく聞こえる

# 組み込みの音色集（#include "@basic/…"・"@ay/…"）の音色。キーは synth-<音源>-library-<名前>
synth-basic-library-pulse_lead = 25% の矩形波のリード。少し遅れてビブラートがかかり、離すと 0.7 秒ほどで消える
synth-basic-library-thin_lead = 12.5% の細い矩形波のリード。鼻にかかったような音で、浅いビブラート
synth-basic-library-pulse_pluck = 25% の矩形波のプラック。すぐに減衰する
synth-basic-library-echo_pluck = 50% の矩形波のプラック。尾を少し長く引く
synth-basic-library-chip_bell = 12.5% の矩形波を長く減衰させたベル
synth-basic-library-tri_bell = 三角波のベル。出だしだけ 1 オクターブ上で、柔らかく響く
synth-basic-library-tri_bass = 三角波のベース。ファミコン風の太い低音
synth-basic-library-pulse_bass = 50% の矩形波のベース。輪郭がはっきりする
synth-basic-library-tri_kick = 三角波の高さを急に落とすキック
synth-basic-library-noise_snare = ノイズのスネア
synth-basic-library-noise_hat = 細かいノイズのハイハット
synth-basic-library-noise_crash = 細かいノイズのクラッシュ。離した後も 2 秒ほど響く
synth-basic-library-tri_tom = 三角波のタム（鳴らした高さが音程）
synth-basic-library-square_lead = 50% の矩形波のリード。丸く太い音で、ビブラートはゆったり
synth-basic-library-thin_bass = 25% の矩形波のベース。細めで、ミックスの中で抜けやすい
synth-basic-library-tri_pluck = 三角波のプラック。丸く柔らかい
synth-basic-library-soft_bell = 25% の矩形波のやわらかいベル。出だしだけ 1 オクターブ上
synth-basic-library-short_kick = 短く締まった三角波のキック
synth-basic-library-pulse_kick = 50% の矩形波のキック。三角波より輪郭がはっきりする
synth-basic-library-tone_snare = パルス波で胴鳴りを足したスネア
synth-basic-library-short_snare = 短く乾いたノイズのスネア
synth-basic-library-open_hat = 余韻を引くオープンハイハット
synth-basic-library-tick_hat = ごく短い刻みのハイハット
synth-basic-library-long_crash = 暗めで長く響くクラッシュ（離した後に 3 秒ほど残る）
synth-basic-library-splash = 短めに散るスプラッシュ
synth-basic-library-low_tom = 低めで長めのタム
synth-basic-library-pulse_tom = 矩形波のタム。三角波より硬い
synth-basic-library-pulse_strings = 25% の矩形波のゆっくり立ち上がるストリングス。ビブラートつき
synth-basic-library-solo_strings = 12.5% の矩形波のソロのストリングス。深めのビブラート
synth-basic-library-tremolo_strings = 三角波のトレモロのストリングス。音量を細かく揺らして弓の刻みを出す
synth-basic-library-pulse_brass = 50% の矩形波のブラス。下から音程が上がって入る
synth-basic-library-fall_brass = 25% の矩形波のブラス。離すと音程が下へ落ちる（フォール）
synth-basic-library-swell_brass = 12.5% の矩形波のブラス。出だしを強く吹いてから一度弱め、ふくらませる
synth-basic-library-pulse_guitar = 50% の矩形波のギター。伸ばすと遅れてビブラートがかかる
synth-basic-library-power_guitar = 25% の矩形波のパワーコードのギター。根音・5 度・オクターブを素早く行き来する
synth-basic-library-mute_guitar = 12.5% の矩形波のブリッジミュートのギター。短く切れる
synth-basic-library-tri_timpani = 三角波のティンパニ。出だしの音程が少し高く、長く響く
synth-basic-library-steel_drum = 25% の矩形波のスチールドラム。出だしだけ 1 オクターブ上で明るく響く
synth-basic-library-cowbell = 12.5% の矩形波のカウベル。5 度上と細かく行き来して金属的に鳴る
synth-basic-library-siren = 50% の矩形波のサイレン。音程がゆっくり大きく上下する
synth-basic-library-riser = 25% の矩形波のライザー。2 オクターブ下から少しずつ上がる
synth-basic-library-alarm = 12.5% の矩形波のアラーム。2 つの高さと音量を交互に鳴らす
synth-ay-3-8912-library-ay_lead = 矩形波のリード。少し遅れてビブラートがかかる
synth-ay-3-8912-library-ay_swell_lead = ゆっくり立ち上がる矩形波のリード。ビブラートと揺れる音程で広がりを出す
synth-ay-3-8912-library-ay_pluck = 矩形波のプラック。すぐに減衰する
synth-ay-3-8912-library-ay_octave_pluck = 出だしだけ 1 オクターブ上で跳ねる矩形波のプラック
synth-ay-3-8912-library-ay_bell = 出だしだけ 1 オクターブ上の、長く減衰するベル
synth-ay-3-8912-library-ay_bass = 矩形波のベース
synth-ay-3-8912-library-ay_pluck_bass = 出だしだけ 1 オクターブ上で頭の立ったベース
synth-ay-3-8912-library-ay_kick = 矩形波の高さを急に落とすキック
synth-ay-3-8912-library-ay_snare = 矩形波とノイズを混ぜたスネア（ノイズの高さは音源全体の %noise）
synth-ay-3-8912-library-ay_hat = ノイズのハイハット（ノイズの高さは音源全体の %noise）
synth-ay-3-8912-library-ay_crash = ノイズのクラッシュ。離した後も 2 秒ほど響く
synth-ay-3-8912-library-ay_tom = 矩形波のタム（鳴らした高さが音程）
synth-ay-3-8912-library-ay_square_lead = 伸ばすリード。ときどきオクターブ上が混ざって、きらっとする
synth-ay-3-8912-library-ay_thin_bass = 1 オクターブ上で鳴らす細いベース
synth-ay-3-8912-library-ay_stab_pluck = すぐに切れる短いプラック。スタッカートの刻みに
synth-ay-3-8912-library-ay_short_bell = 出だしだけ 5 度上が鳴る、短く消えるベル
synth-ay-3-8912-library-ay_chime = 和音を駆け下りる短いチャイム
synth-ay-3-8912-library-ay_short_kick = 短く締まったキック
synth-ay-3-8912-library-ay_noise_kick = ノイズを混ぜた太いキック
synth-ay-3-8912-library-ay_short_snare = 短く乾いたノイズのスネア
synth-ay-3-8912-library-ay_tone_snare = 胴鳴りを強めたスネア
synth-ay-3-8912-library-ay_open_hat = 余韻を引くオープンハイハット
synth-ay-3-8912-library-ay_tick_hat = ごく短い刻みのハイハット。高い音程を混ぜて硬くする
synth-ay-3-8912-library-ay_long_crash = 長く響くクラッシュ（離した後に 3 秒ほど残る）。高い音程を混ぜて金属的にする
synth-ay-3-8912-library-ay_splash = 短めに散るスプラッシュ
synth-ay-3-8912-library-ay_low_tom = 低めで長めのタム
synth-ay-3-8912-library-ay_noise_tom = ノイズを混ぜたタム。かすれた音
synth-ay-3-8912-library-ay_strings = 矩形波のゆっくり立ち上がるストリングス。ビブラートつき
synth-ay-3-8912-library-ay_solo_strings = 矩形波のソロのストリングス。深めのビブラート
synth-ay-3-8912-library-ay_tremolo_strings = 矩形波のトレモロのストリングス。音量を細かく揺らして弓の刻みを出す
synth-ay-3-8912-library-ay_brass = 矩形波のブラス。下から音程が上がって入る
synth-ay-3-8912-library-ay_fall_brass = 矩形波のブラス。離すと音程が下へ落ちる（フォール）
synth-ay-3-8912-library-ay_swell_brass = 矩形波のブラス。出だしを強く吹いてから一度弱め、ふくらませる
synth-ay-3-8912-library-ay_guitar = 矩形波のギター。伸ばすと遅れてビブラートがかかる
synth-ay-3-8912-library-ay_power_guitar = 矩形波のパワーコードのギター。根音・5 度・オクターブを素早く行き来する
synth-ay-3-8912-library-ay_mute_guitar = 矩形波のブリッジミュートのギター。短く切れる
synth-ay-3-8912-library-ay_timpani = 矩形波のティンパニ。出だしの音程が少し高く、長く響く
synth-ay-3-8912-library-ay_steel_drum = 矩形波のスチールドラム。出だしだけ 1 オクターブ上で明るく響く
synth-ay-3-8912-library-ay_cowbell = 矩形波のカウベル。5 度上と細かく行き来して金属的に鳴る
synth-ay-3-8912-library-ay_siren = 矩形波のサイレン。音程がゆっくり大きく上下する
synth-ay-3-8912-library-ay_riser = 矩形波のライザー。2 オクターブ下から少しずつ上がる
synth-ay-3-8912-library-ay_alarm = 矩形波のアラーム。2 つの高さと音量を交互に鳴らす
synth-buzzer-library-buzz_lead = 50% の矩形波のリード。少ししてからビブラートがかかる
synth-buzzer-library-buzz_thin_lead = 12.5% のパルス波の細いリード。鼻にかかった音で、ビブラートは浅い
synth-buzzer-library-buzz_octave_lead = 25% のパルス波のリード。数フレームごとにオクターブ上へ跳ぶので、1 音でも厚く聞こえる
synth-buzzer-library-buzz_bass = 飾りのない 50% の矩形波のベース
synth-buzzer-library-buzz_pulse_bass = 飾りのない 25% のパルス波のベース。少し細い音
synth-buzzer-library-buzz_walk_bass = 50% の矩形波のベース。数フレームごとにオクターブ上へ跳び、歩くような動きになる
synth-buzzer-library-buzz_siren = 50% の矩形波のサイレン。音程がゆっくり大きく上下する
synth-buzzer-library-buzz_riser = 25% のパルス波のライザー。2 オクターブ下からだんだん上がってくる
synth-buzzer-library-buzz_alarm = 12.5% のパルス波のアラーム。2 つの高さを交互に鳴らす

# 組み込みの音色集のファイルのコメントの行（MCP の get_tones で本文を表示の言語にするとき差し替える）。キーは synth-<音源>-tonefile-<ファイル>-<何番目のコメントか>。日本語はファイルのコメントと同じにする
synth-basic-tonefile-all-1 = basic の音色集をまとめて読む（#include "@basic/all"）
synth-basic-tonefile-bass-1 = basic の音色集：ベース（#include "@basic/bass"）。o2 前後で使う
synth-basic-tonefile-bell-1 = basic の音色集：ベル（#include "@basic/bell"）。o5 前後の単音の旋律で使う
synth-basic-tonefile-crash-1 = basic の音色集：クラッシュ（#include "@basic/crash"）。離した後も響く（@env の / の後ろ）
synth-basic-tonefile-drums-1 = basic の音色集のドラムをまとめて読む（#include "@basic/drums"）
synth-basic-tonefile-hat-1 = basic の音色集：ハイハット（#include "@basic/hat"）
synth-basic-tonefile-kick-1 = basic の音色集：キック（#include "@basic/kick"）。三角波の高さを急に落とす
synth-basic-tonefile-lead-1 = basic の音色集：リード（#include "@basic/lead"）。o5 前後の旋律で使う。音量は曲の v で決める
synth-basic-tonefile-pluck-1 = basic の音色集：プラック（#include "@basic/pluck"）。アルペジオ向け
synth-basic-tonefile-snare-1 = basic の音色集：スネア（#include "@basic/snare"）。ノイズの細かさを高さで決める
synth-basic-tonefile-tom-1 = basic の音色集：タム（#include "@basic/tom"）。鳴らした高さが音程
synth-basic-tonefile-strings-1 = basic の音色集：ストリングス（#include "@basic/strings"）。o4 前後の旋律で使う
synth-basic-tonefile-brass-1 = basic の音色集：ブラス（#include "@basic/brass"）。o4 前後の旋律で使う
synth-basic-tonefile-guitar-1 = basic の音色集：ギター（#include "@basic/guitar"）。o3 前後のリフで使う
synth-basic-tonefile-perc-1 = basic の音色集：音程のある打楽器（#include "@basic/perc"）。o2〜o4 で鳴らす。離した後も響く（@env の / の後ろ）
synth-basic-tonefile-fx-1 = basic の音色集：効果音（#include "@basic/fx"）。長い音で鳴らす展開の効果音
synth-ay-3-8912-tonefile-all-1 = AY / YM の音色集をまとめて読む（#include "@ay/all"）
synth-ay-3-8912-tonefile-bass-1 = AY / YM の音色集：ベース（#include "@ay/bass"）。o2 前後で使う
synth-ay-3-8912-tonefile-bell-1 = AY / YM の音色集：ベル（#include "@ay/bell"）。o5 前後の単音の旋律で使う
synth-ay-3-8912-tonefile-crash-1 = AY / YM の音色集：クラッシュ（#include "@ay/crash"）。ノイズだけ。離した後も響く（@env の / の後ろ）
synth-ay-3-8912-tonefile-drums-1 = AY / YM の音色集のドラムをまとめて読む（#include "@ay/drums"）
synth-ay-3-8912-tonefile-hat-1 = AY / YM の音色集：ハイハット（#include "@ay/hat"）。ノイズだけ。ノイズの高さは音源全体の %noise
synth-ay-3-8912-tonefile-kick-1 = AY / YM の音色集：キック（#include "@ay/kick"）。矩形波の高さを急に落とす
synth-ay-3-8912-tonefile-lead-1 = AY / YM の音色集：リード（#include "@ay/lead"）。o5 前後の旋律で使う。音量は曲の v で決める
synth-ay-3-8912-tonefile-pluck-1 = AY / YM の音色集：プラック（#include "@ay/pluck"）。アルペジオ向け
synth-ay-3-8912-tonefile-snare-1 = AY / YM の音色集：スネア（#include "@ay/snare"）。矩形波とノイズを混ぜる。ノイズの高さは音源全体の %noise
synth-ay-3-8912-tonefile-tom-1 = AY / YM の音色集：タム（#include "@ay/tom"）。鳴らした高さが音程
synth-ay-3-8912-tonefile-strings-1 = AY / YM の音色集：ストリングス（#include "@ay/strings"）。o4 前後の旋律で使う
synth-ay-3-8912-tonefile-brass-1 = AY / YM の音色集：ブラス（#include "@ay/brass"）。o4 前後の旋律で使う
synth-ay-3-8912-tonefile-guitar-1 = AY / YM の音色集：ギター（#include "@ay/guitar"）。o3 前後のリフで使う
synth-ay-3-8912-tonefile-perc-1 = AY / YM の音色集：音程のある打楽器（#include "@ay/perc"）。o2〜o4 で鳴らす。離した後も響く（@env の / の後ろ）
synth-ay-3-8912-tonefile-fx-1 = AY / YM の音色集：効果音（#include "@ay/fx"）。長い音で鳴らす展開の効果音
synth-buzzer-tonefile-all-1 = buzzer の音色集をまとめて読む（#include "@buzzer/all"）
synth-buzzer-tonefile-lead-1 = buzzer の音色集：リード（#include "@buzzer/lead"）。o4〜o6 の旋律で使う。音量は変わらないので、波形（デューティ比）・ビブラート・アルペジオで音色を作る
synth-buzzer-tonefile-bass-1 = buzzer の音色集：ベース（#include "@buzzer/bass"）。o3 前後で使う。ブザーは低い音が出にくいので高めの音域で使う
synth-buzzer-tonefile-fx-1 = buzzer の音色集：効果音（#include "@buzzer/fx"）。長い音で鳴らす展開の効果音。音量は変わらないので、音程の動きで作る
