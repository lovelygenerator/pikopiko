# 音源 fm4 の説明（キーは `synth-<音源>`・`-tone-<n>`・`-param-<名前>`・`-option-<名前>`・`-library-<名前>`。
# `pikopiko::synth::text_key` を見る）。build.rs（pikopiko-textgen）が静的な表にする。
# キーはどの言語でも同じにする。

synth-fm4 = 16 ビット機向けの 4 オペレーター FM 音源（架空のチップ）。FM 6ch（トラック A〜F）、FM 音源の一般的な 8 つのアルゴリズムとエンベロープ、11 ビットの F ナンバーとブロックによる音程の量子化。PSG は持たないので、範囲つきの `#synth` で sn76489 などと組み合わせる
synth-fm4-tone-0 = サイン波（オペレーター 1 つ）
synth-fm4-tone-1 = エレクトリックピアノ
synth-fm4-tone-2 = ベース
synth-fm4-tone-3 = ブラス
synth-fm4-tone-4 = ベル
synth-fm4-tone-5 = オルガン
synth-fm4-tone-6 = ストリングス（ゆっくりのアタック）
synth-fm4-tone-7 = リード
synth-fm4-param-pan = このトラックのパン位置。0 = 左、8 = 中央、16 = 右
synth-fm4-param-lfo = LFO の速さ（音源全体）。0 = 止める、1〜8 = 約 3.98・5.56・6.02・6.37・6.88・9.63・48.1・72.2Hz
synth-fm4-param-ams = このトラックの音量の揺れの深さ。0 = なし、1〜3 = 約 1.4・5.9・11.8dB。音色の AM が 1 のオペレーターだけが揺れる
synth-fm4-param-pms = このトラックの音程の揺れの深さ。0 = なし、1〜7 = 約 3.4・6.7・10・14・20・40・80 セント
synth-fm4-param-bits = 出力の分解能（音源全体、ビット）。14 = そのまま、9 = 実機の DAC のような粗さ
synth-fm4-param-ssg1 = このトラックのオペレーター 1 の SSG-EG の形。0〜7 = 使わない、8〜15 = FM 音源の一般的な 8 つの形（8 くり返し・9 下がって止まる・10 往復・11 下がって大きいまま止まる・12 逆向きのくり返し・13 上がって止まる・14 逆向きの往復・15 上がって無音で止まる）
synth-fm4-param-ssg2 = このトラックのオペレーター 2 の SSG-EG の形。0〜7 = 使わない、8〜15 = FM 音源の一般的な 8 つの形（8 くり返し・9 下がって止まる・10 往復・11 下がって大きいまま止まる・12 逆向きのくり返し・13 上がって止まる・14 逆向きの往復・15 上がって無音で止まる）
synth-fm4-param-ssg3 = このトラックのオペレーター 3 の SSG-EG の形。0〜7 = 使わない、8〜15 = FM 音源の一般的な 8 つの形（8 くり返し・9 下がって止まる・10 往復・11 下がって大きいまま止まる・12 逆向きのくり返し・13 上がって止まる・14 逆向きの往復・15 上がって無音で止まる）
synth-fm4-param-ssg4 = このトラックのオペレーター 4 の SSG-EG の形。0〜7 = 使わない、8〜15 = FM 音源の一般的な 8 つの形（8 くり返し・9 下がって止まる・10 往復・11 下がって大きいまま止まる・12 逆向きのくり返し・13 上がって止まる・14 逆向きの往復・15 上がって無音で止まる）
synth-fm4-param-sd1 = このトラックのオペレーター 1 の音程のずれ（セント）。2400 = ずらさない、1200 = 1 オクターブ下、3600 = 1 オクターブ上。FM 音源の 3 チャンネル目の特殊モードの代わりで、どのトラックでも使える
synth-fm4-param-sd2 = このトラックのオペレーター 2 の音程のずれ（セント）。2400 = ずらさない、1200 = 1 オクターブ下、3600 = 1 オクターブ上。FM 音源の 3 チャンネル目の特殊モードの代わりで、どのトラックでも使える
synth-fm4-param-sd3 = このトラックのオペレーター 3 の音程のずれ（セント）。2400 = ずらさない、1200 = 1 オクターブ下、3600 = 1 オクターブ上。FM 音源の 3 チャンネル目の特殊モードの代わりで、どのトラックでも使える
synth-fm4-param-sd4 = このトラックのオペレーター 4 の音程のずれ（セント）。2400 = ずらさない、1200 = 1 オクターブ下、3600 = 1 オクターブ上。FM 音源の 3 チャンネル目の特殊モードの代わりで、どのトラックでも使える
synth-fm4-option-clock = クロック周波数（Hz）。既定は 8000000。音程の刻みとエンベロープの速さが変わる
synth-fm4-library-fm4_lead = のこぎり波に近いリード（帰還）。内蔵の @7
synth-fm4-library-fm4_square_lead = 2 倍のモジュレーターで奇数の倍音が多い、矩形波に近いリード
synth-fm4-library-fm4_organ = 4 つのキャリアを 0.5・1・2・3 倍に並べたオルガン。内蔵の @5
synth-fm4-library-fm4_epiano = 硬い打鍵と柔らかい胴のエレクトリックピアノ。早く減衰する。内蔵の @1
synth-fm4-library-fm4_clav = 直列のモジュレーターで鼻にかかった、短くはじくクラビネット
synth-fm4-library-fm4_bell = 整数でない倍率の比で響き、減衰するベル。内蔵の @4
synth-fm4-library-fm4_glock = 明るく短いグロッケン
synth-fm4-library-fm4_bass = モジュレーターが早く下がって「ブン」と鳴る、16 ビット機らしいベース。内蔵の @2
synth-fm4-library-fm4_sub_bass = 倍音の少ない、低く丸いベース
synth-fm4-library-fm4_brass = 遅めのアタックでふくらむブラス。内蔵の @3
synth-fm4-library-fm4_syn_brass = 帰還と直列のモジュレーターで明るい、シンセブラス
synth-fm4-library-fm4_strings = ゆっくり立ち上がり、デチューンで広がるストリングス。内蔵の @6
synth-fm4-library-fm4_kick = 倍音の少ない低いキック（音程の下がりはない）
synth-fm4-library-fm4_snare = 高い倍率と強い帰還で雑音に近くしたスネア
synth-fm4-library-fm4_tom = 短く減衰するタム。音の高さで鳴らし分ける
synth-fm4-library-fm4_harp = 柔らかくはじいて短く減衰するハープ
synth-fm4-library-fm4_tubular = 長く響き、金属的な倍音が残るチューブラーベル
synth-fm4-library-fm4_slap_bass = モジュレーターが速く下がり、弾く瞬間が明るいスラップベース
synth-fm4-library-fm4_horn = 柔らかく立ち上がり、ビブラートのかかるホルン
synth-fm4-library-fm4_slow_strings = とてもゆっくり立ち上がり、ビブラートのかかるストリングス
synth-fm4-library-fm4_solo_strings = 明るく、深めのビブラートがかかるソロのストリングス
synth-fm4-library-fm4_short_kick = すぐに消える短いキック
synth-fm4-library-fm4_punch_kick = 高さが一瞬で落ち、アタックの強いキック
synth-fm4-library-fm4_short_snare = 雑音に近い、短く締まったスネア
synth-fm4-library-fm4_low_snare = 胴の鳴りが多い、低めのスネア
synth-fm4-library-fm4_low_tom = 倍音の少ない、少し長く響く低いタム
synth-fm4-library-fm4_drop_tom = 高いところから大きく落ちる、エレクトロ風のタム
synth-fm4-library-fm4_hat = 帰還と高い倍率で作った、短く閉じたハイハット
synth-fm4-library-fm4_open_hat = 少し長く鳴るオープンハイハット
synth-fm4-library-fm4_tick_hat = ごく短い、刻むためのハイハット
synth-fm4-library-fm4_crash = 離した後も長く響くクラッシュシンバル
synth-fm4-library-fm4_ride = 雑音を控えめにした、音程感のあるライドシンバル
synth-fm4-library-fm4_splash = 短めに消えるスプラッシュシンバル
synth-fm4-library-fm4_timpani = 打った瞬間にわずかに高さが下がるティンパニ
synth-fm4-library-fm4_marimba = 木を叩いたような短いマリンバ
synth-fm4-library-fm4_cowbell = 金属的で甲高いカウベル
synth-fm4-library-fm4_siren = 音程がゆっくり大きく上下するサイレン
synth-fm4-library-fm4_riser = 2 オクターブ下からだんだん上がってくるライザー
synth-fm4-library-fm4_laser = 高さが上から下へくり返し落ちる、レーザーのような音
synth-fm4-library-fm4_guitar = 強い帰還と直列のモジュレーターで歪ませたギター
synth-fm4-library-fm4_clean_guitar = 歪みのない、はじいて伸びるクリーンギター
synth-fm4-library-fm4_mute_guitar = ミュートして短く刻むギター
synth-fm4-tonefile-lead-1 = fm4 の音色集：lead（#include "@fm4/lead"）。o5 前後のリード。organ は 4 つのキャリアを倍音に並べる
synth-fm4-tonefile-lead-2 = @fm の値の並び：アルゴリズム 帰還 / オペレーター 1〜4 の AR DR SR RR SL TL KS ML DT AM
synth-fm4-tonefile-pluck-1 = fm4 の音色集：pluck（#include "@fm4/pluck"）。o4〜o5 の打鍵・はじく音
synth-fm4-tonefile-pluck-2 = @fm の値の並び：アルゴリズム 帰還 / オペレーター 1〜4 の AR DR SR RR SL TL KS ML DT AM
synth-fm4-tonefile-bell-1 = fm4 の音色集：bell（#include "@fm4/bell"）。o5〜o6 のベル
synth-fm4-tonefile-bell-2 = @fm の値の並び：アルゴリズム 帰還 / オペレーター 1〜4 の AR DR SR RR SL TL KS ML DT AM
synth-fm4-tonefile-bass-1 = fm4 の音色集：bass（#include "@fm4/bass"）。o2 前後のベース
synth-fm4-tonefile-bass-2 = @fm の値の並び：アルゴリズム 帰還 / オペレーター 1〜4 の AR DR SR RR SL TL KS ML DT AM
synth-fm4-tonefile-brass-1 = fm4 の音色集：brass（#include "@fm4/brass"）。o4 前後のブラス
synth-fm4-tonefile-brass-2 = @fm の値の並び：アルゴリズム 帰還 / オペレーター 1〜4 の AR DR SR RR SL TL KS ML DT AM
synth-fm4-tonefile-strings-1 = fm4 の音色集：strings（#include "@fm4/strings"）。o4 前後のストリングス（ゆっくりのアタック）
synth-fm4-tonefile-strings-2 = @fm の値の並び：アルゴリズム 帰還 / オペレーター 1〜4 の AR DR SR RR SL TL KS ML DT AM
synth-fm4-tonefile-kick-1 = fm4 の音色集：kick（#include "@fm4/kick"）。o1〜o2 で鳴らすキック
synth-fm4-tonefile-kick-2 = @fm の値の並び：アルゴリズム 帰還 / オペレーター 1〜4 の AR DR SR RR SL TL KS ML DT AM
synth-fm4-tonefile-snare-1 = fm4 の音色集：snare（#include "@fm4/snare"）。o1〜o2 で鳴らすスネア
synth-fm4-tonefile-snare-2 = @fm の値の並び：アルゴリズム 帰還 / オペレーター 1〜4 の AR DR SR RR SL TL KS ML DT AM
synth-fm4-tonefile-tom-1 = fm4 の音色集：tom（#include "@fm4/tom"）。o1〜o3 で鳴らすタム
synth-fm4-tonefile-tom-2 = @fm の値の並び：アルゴリズム 帰還 / オペレーター 1〜4 の AR DR SR RR SL TL KS ML DT AM
synth-fm4-tonefile-guitar-1 = fm4 の音色集：guitar（#include "@fm4/guitar"）。o3 前後のギター
synth-fm4-tonefile-guitar-2 = @fm の値の並び：アルゴリズム 帰還 / オペレーター 1〜4 の AR DR SR RR SL TL KS ML DT AM
synth-fm4-tonefile-perc-1 = fm4 の音色集：perc（#include "@fm4/perc"）。o2〜o4 で鳴らす音程のある打楽器。離した後も響く
synth-fm4-tonefile-perc-2 = @fm の値の並び：アルゴリズム 帰還 / オペレーター 1〜4 の AR DR SR RR SL TL KS ML DT AM
synth-fm4-tonefile-fx-1 = fm4 の音色集：fx（#include "@fm4/fx"）。長い音で鳴らす展開の効果音
synth-fm4-tonefile-fx-2 = @fm の値の並び：アルゴリズム 帰還 / オペレーター 1〜4 の AR DR SR RR SL TL KS ML DT AM
synth-fm4-tonefile-hat-1 = fm4 の音色集：hat（#include "@fm4/hat"）。o1 で鳴らすハイハット。帰還 7 と高い倍率で金属的な雑音を作る
synth-fm4-tonefile-hat-2 = @fm の値の並び：アルゴリズム 帰還 / オペレーター 1〜4 の AR DR SR RR SL TL KS ML DT AM
synth-fm4-tonefile-crash-1 = fm4 の音色集：crash（#include "@fm4/crash"）。o1 で鳴らすシンバル。離した後も響く
synth-fm4-tonefile-crash-2 = @fm の値の並び：アルゴリズム 帰還 / オペレーター 1〜4 の AR DR SR RR SL TL KS ML DT AM
synth-fm4-tonefile-drums-1 = fm4 の音色集：ドラムをまとめて読む（#include "@fm4/drums"）
synth-fm4-tonefile-all-1 = fm4 の音色集：全部をまとめて読む（#include "@fm4/all"）
