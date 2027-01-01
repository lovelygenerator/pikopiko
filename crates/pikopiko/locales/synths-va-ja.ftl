# 拡張音源 va の説明（キーは `synth-<音源>`・`-tone-<番号>`・`-param-<名前>`・`-option-<名前>`・`-preset-<名前>`・`-library-<名前>`。
# pikopiko::synth::text_key）。build.rs（pikopiko-textgen）が表にして埋め込み、SynthSpec::description などが引く。
# どの言語も同じキーを持つ。

synth-va = バーチャルアナログ（アナログシンセを模した）音源。トランス・future bass などのシンセ音楽向け。スーパーソウ、FM、フィルター（フォルマント・弦楽器の胴の共鳴を含む）、弓のノイズ、2 つの LFO、ポリフォニック、サイドチェイン、ドラム、リバーブ、ディレイを持つ
synth-va-tone-0 = 鋸歯状波
synth-va-tone-1 = スーパーソウ(鋸歯状波7音を少しずつずらして重ね、左右に広げる。既定)
synth-va-tone-2 = 矩形波
synth-va-tone-3 = サイン波(サブベースなど)
synth-va-tone-4 = ホワイトノイズ(フィルターと組み合わせてライザーなどに使う)
synth-va-tone-5 = キック(胴のサイン波が急降下し、すぐ消える 2 つ目のモード・ビーターのノイズ・1 オクターブ下のサブを重ねる。鳴らした高さが最後の音程で、o1 g 前後)。duck の起点になる
synth-va-tone-6 = クラップ(2 つの帯域のノイズを 4 回はじけさせ(最後が一番強い)、短い残響のような尾を引く)
synth-va-tone-7 = ハイハット(808 系：矩形波 6 つとノイズを 2 本のバンドパスとハイパスに通す。長さは decay。長くするとオープン。choke でオープンをクローズで止められる)
synth-va-tone-8 = スネア(膜のモード 4 本と、2 つの帯域の響き線のノイズ。弱く叩くと響き線が勝つ。長さは decay)
synth-va-tone-9 = タム(音程が少し下がる膜のモード 3 本に、低いノイズの「どすっ」を足す。鳴らした高さが音程)
synth-va-tone-10 = クラッシュシンバル(6 つの矩形波を金属的な比で重ねてノイズを混ぜる。高い帯域が先に消える。長さは decay)
synth-va-tone-11 = 808 系のキック(長く伸びるサイン波。鳴らした高さが音程で、ベースを兼ねられる。decay を長めに)。duck の起点になる
synth-va-tone-12 = FM(2 オペレーター。サイン波でサイン波の位相を動かす。ベル・オルゴール・マレット・エレピなど。fm_ratio・fm_index で音色を決める)
synth-va-tone-14 = サンプラー(VaSynth::set_sample で登録した録音を、音符の高さで鳴らす。エンベロープ・フィルター・エフェクトは普通の音色と同じ。smp でスロットを選び、smp_loop で繰り返し、smp_start で頭を切る。1 音ずつで、和音では 1 音目だけが鳴る)
synth-va-tone-15 = 多オペレーター FM(サイン波のオペレーター 2〜6 本をアルゴリズムでつなぐ。オペレーターごとに比・深さ・減衰を持つので、ベルや電気ピアノの整数倍でない倍音と、高い倍音から消える余韻が作れる。本数は fmx_ops、つなぎ方は fmx_algo)
synth-va-tone-16 = 加算合成(サイン波を最大 32 本、倍音として重ねる。倍音の数 add_n・音量の傾き add_tilt・高い倍音ほど速く消える度合い add_dtilt・倍音のずれ add_inh・ハンマーの打つ位置 add_hammer などの曲線で決める。ピアノのように 2.5kHz 以上の倍音まで必要な音向けで、ユニゾン fm_uni・fm_det は弦の数と離調に使う)
synth-va-tone-17 = 物理モデルの弦(遅延線のループで、はじいた弦の振動を作る。減衰 str_decay・高域の減衰 str_damp・弾く硬さ str_hard・弾く位置 str_pos。離すとダンパーで止まる)
synth-va-tone-18 = ノイズ(息)で鳴らす管(tube_mode 1 = 管とジェット:歌口の息の流れと管の遅延線で、安定した音の芯に息の音が乗るフルート・尺八向け、0 = 共鳴の束:息を倍音に並べた鋭い共鳴に通す、砂や風のような共鳴音向け。鍵を離すと息を止める)
synth-va-tone-19 = ティンパニ(膜の振動を共振器で鳴らす。鳴らした高さが主な音で、約 1.5・2・2.4 倍の振動が重なる。音程は下がらず、叩き足しても鳴りが途切れないのでロール向き。撥の硬さ timp_mallet・打つ位置 timp_pos・低い「ドン」timp_thump・手で止める timp_damp、余韻は decay)
synth-va-tone-20 = スーパーパルス(矩形波を voices 声少しずつずらして重ね、左右に広げる。幅は pw、重ね方はスーパーソウと同じ voices・detune・width・uni_*。チップチューン風の厚いリードやパッド)
synth-va-tone-21 = リム(808 系：約 455Hz と約 1.67kHz の短い共振とクリック。サイドスティック・リムショット)
synth-va-tone-22 = カウベル(808 系：540Hz と 800Hz の矩形波をバンドパスに通す。頭が速く減り、残りは decay)
synth-va-tone-23 = シェイカー(高い帯域のノイズ。立ち上がりを数 ms 丸める)
synth-va-tone-24 = タンバリン(高い金属の鈴とノイズを間隔のずれた 3 回のバーストで鳴らし、鈴の残りを引く。長さは decay)
synth-va-tone-25 = ライドシンバル(クラッシュより低い比の金属成分に、v で大きくなるベルと撥の当たりを足す。長さは decay)
synth-va-tone-26 = リードで鳴らす管と自由リード(reed_mode 0 = 管とリード:振動するリードの隙間を口と管の圧の差が押し閉じ、流れが管で共鳴する。reed_bore 0 円錐はバグパイプのチャンター・ショーム、1 円筒はドローン、1 = 自由リード:枠を抜けて振れるリード、アコーディオン・コンサーティーナ向け。吹く圧 reed_press・硬さ reed_stiff・揺らぎ reed_wobble。鍵を離すと息を止める)
synth-va-tone-13 = ウェーブテーブル(1 周期の波形を並べた表の中を wt_pos で滑らかに動かす。表は wt で選び、wt_warp で位相をゆがめる。ダブステップのうなり・声のようなリード・デジタルなパッドなど。voices・detune でスーパーソウと同じく重ねられ、1 声にするには %voices=1)
synth-va-param-cutoff = ローパスフィルターの開き具合。0 = 20Hz、127 = 約20kHz(全開)
synth-va-param-res = フィルターの共振(レゾナンス)。大きいほどクセの強い音
synth-va-param-fenv = 音の出だしでフィルターを開く量(cutoff と同じ単位)。プラック音に使う
synth-va-param-fdecay = fenv で開いたフィルターが閉じる速さ(10ms 単位)
synth-va-param-attack = 音量の立ち上がりの時間(10ms 単位)
synth-va-param-decay = 音量が sustain まで下がる速さ(10ms 単位)。ドラムでは音の長さ
synth-va-param-sustain = 鳴らし続けている間の音量(%)
synth-va-param-release = 音を離してから消えるまでの速さ(10ms 単位)
synth-va-param-detune = スーパーソウ(@1)の7音の音程のずれの幅
synth-va-param-width = スーパーソウ(@1)の左右の広がり
synth-va-param-gain = このトラックの音量(%)。v より細かいミックスの調整用
synth-va-param-drive = 歪み(サチュレーション)。倍音が増えて太く、前に出る音になる。音量の前にかかるので、弾く強さによらず同じだけ歪む(tdrive も参照)
synth-va-param-sub = 1オクターブ下のサイン波を足す量(%)。フィルターを通さない重低音。音程のある音色だけ
synth-va-param-ftype = フィルターの種類。0 = ローパス、1 = ハイパス、2 = バンドパス、3 = ノッチ。cutoff・res・fenv はどれにも効く
synth-va-param-fslope = フィルターの傾き。0 = 12dB/oct、1 = 24dB/oct(2段重ね。急に削る)
synth-va-param-hpf = フィルターの前に通す、低音を削るハイパス(cutoff と同じ単位。0 = 使わない)。スーパーソウの低音を削ってベースと分けるのに使う
synth-va-param-pw = 矩形波(@2)とスーパーパルス(@20)のパルス幅(%)。50 = 普通の矩形波。小さいほど細く鼻にかかった音
synth-va-param-lfo_wave = LFO の波形。0 = サイン、1 = 三角、2 = のこぎり(下がる)、3 = 矩形、4 = ランダム(1周期ごとに値を取り直す)
synth-va-param-lfo_rate = LFO の速さ(0.1Hz 単位。50 = 5Hz)。lfo_sync が 0 のときに使う
synth-va-param-lfo_sync = LFO の1周期を16分音符の数で決める(曲のテンポに合わせる。4 = 4分音符、16 = 1小節)。0 = lfo_rate を使う
synth-va-param-lfo_depth = LFO の深さ(%)。0 = 使わない。100 のとき、音程 ±200セント、cutoff ±64、音量 0〜100%、パン ±8、パルス幅 ±45%、osc2_mix ±50%、FM の深さ ±5、母音 ±200(2つ分)
synth-va-param-lfo_dest = LFO で揺らす先。0 = 音程、1 = cutoff、2 = 音量、3 = パン、4 = パルス幅(@2)、5 = 2つ目の発振器の音量(osc2_mix)、6 = FM の深さ(@12)、7 = 母音(vowel)、8 = EQ の 1 バンド目の周波数(ワウ。eq_type を選ぶ)、9 = ウェーブテーブルの位置(wt_pos、@13)、10 = 共振(res)、11 = リバーブへの送り(rev)、12 = ディレイへの送り(dly)、13 = 歪みの量(tdrive)、14 = 2つ目の発振器の音程(osc2)、15 = ハードシンクの高さ(sync_pitch。sync を 1 にする。±24 半音)、16 = ノイズの層の量(noise。±50%)、17 = グラニュラーの読む位置(gr_pos。±50)、18 = 粒の長さ(gr_size。1/2〜2 倍)、19 = グラニュラーのかかり具合(grain。±50)
synth-va-param-lfo_key = 1 = 新しい音のたびに LFO を頭から始める。0 = 曲の頭から止めずに回す(拍に合ったうねり)
synth-va-param-voices = スーパーソウ(@1)・スーパーパルス(@20)・ウェーブテーブル(@13)で重ねる声の数。多いほど厚い
synth-va-param-osc2 = 2つ目の発振器(層)。0 = なし、1 = 鋸歯状波、2 = 矩形波(pw に従う)、3 = サイン波。ドラム以外の音色に重なる
synth-va-param-osc2_oct = 2つ目の発振器のオクターブ。0 = 2つ下、2 = 同じ、4 = 2つ上
synth-va-param-osc2_fine = 2つ目の発振器の音程の微調整。50 = ずれなし、0〜100 で -50〜+50 セント(少しずらすとうなりで太くなる)
synth-va-param-osc2_mix = 2つ目の発振器の音量(%、1つ目に対して)
synth-va-param-lfo2_wave = 2つ目の LFO の波形(lfo_wave と同じ)。2つの LFO は別の先にも同じ先にも向けられる(同じ先なら足し合わせる)
synth-va-param-lfo2_rate = 2つ目の LFO の速さ(lfo_rate と同じ)
synth-va-param-lfo2_sync = 2つ目の LFO の1周期(lfo_sync と同じ)
synth-va-param-lfo2_depth = 2つ目の LFO の深さ(lfo_depth と同じ)。0 = 使わない
synth-va-param-lfo2_dest = 2つ目の LFO で揺らす先(lfo_dest と同じ)。音量とフィルターを同時に揺らす「ワブル」などに
synth-va-param-lfo2_key = 2つ目の LFO を新しい音のたびに頭から始めるか(lfo_key と同じ)
synth-va-param-penv = 音程のエンベロープ。新しい音の出だしの高さのずれ(半音。48 = ずれなし、0〜96 で -48〜+48 半音)。pdecay の速さで元の高さへ戻る。プラックの頭の跳ねやピッチが落ちてくるリードに
synth-va-param-pdecay = 音程のエンベロープが元の高さへ戻る速さ(10ms 単位)
synth-va-param-fm_ratio = FM(@12)の変調の周波数の比(0.01 単位。100 = 鳴らした高さと同じ、200 = 2倍)。整数倍は楽器らしい音、350 や 140 のような半端な比はベル・金属の響き
synth-va-param-fm_index = FM(@12)の深さ(0.1 単位。0 = サイン波、20 = 2)。大きいほど倍音が増えて明るく硬い音
synth-va-param-fm_env = FM(@12)の出だしで深さに足す量(fm_index と同じ単位)。fm_decay で減る。叩いた瞬間だけ明るいベル・マレットに
synth-va-param-fm_decay = fm_env で足した深さが減る速さ(10ms 単位)
synth-va-param-fm_fb = FM(@12)の変調の帰還(%)。大きいほど鋸歯状波のような倍音が増え、ざらつく
synth-va-param-formant = フォルマント(母音)のフィルターのかかり具合(%)。0 = なし、100 = 母音の帯域だけを通す。声のようなリード・ボーカルチョップの代わりに
synth-va-param-vowel = 母音。0 = あ、100 = い、200 = う、300 = え、400 = お。間の値は隣り合う母音の間(LFO や %vowel=値,音長 で動かすと「あーいー」としゃべるような音)
synth-va-param-formant_shift = フォルマントの高さをずらす(半音。12 = ずれなし、0〜24 で -12〜+12)。上げると小さな声・かわいい声、下げると太い声
synth-va-param-body = 弦楽器の胴の共鳴のかかり具合(%)。0 = なし。ヴァイオリンの胴が強める帯域(約 275・460・540・1100・2900Hz)を足して、鋸歯状波を弦楽器らしい音色にする
synth-va-param-body_shift = 胴の共鳴の高さ(半音。24 = ヴァイオリン、0〜36 で -24〜+12)。下げると大きな楽器の胴：約 19 = ヴィオラ、7 = チェロ、0 = コントラバス
synth-va-param-bow = 弓がこすれる音の大きさ(%)。0 = なし。鳴っている間ずっと、息のような高い音(約 3200Hz)を足す。音量のエンベロープとフィルターを通る
synth-va-param-scratch = 弾き始めのざらつきの大きさ(%)。0 = なし。音の頭の数十 ms だけ、こするような音(約 900Hz)を足す
synth-va-param-lfo_fade = LFO を新しい音の頭から深くしていく時間(10ms 単位)。0 = すぐ全部の深さ。伸ばした音の途中から揺れ始めるビブラートに(つないだ音では始め直さない)
synth-va-param-lfo2_fade = 2つ目の LFO を深くしていく時間(10ms 単位、lfo_fade と同じ)
synth-va-param-poly = 1 = ポリフォニック(既定)：音ごとに音量のエンベロープ・フィルターを持つ(一般的なシンセと同じ。和音の一部を変えると、残る音は鳴り続け、外した音は release で消え、足した音だけが出だしから鳴る。離した音の余韻は次の音と重なる)。0 = パラフォニック(単音は前の音を止めて鳴らし、和音は出だしと消え方を全体で共有。軽い)
synth-va-param-humanize = 音ごとのばらつき(%、poly=1 のとき)。和音の 2 音目から先を最大 25ms 遅らせ、音程を最大 ±8 セントずらす(合奏・重音らしさ)。毎回同じばらつき
synth-va-param-hum_time = 続けて打つ音の鳴り始めのばらつき(%、poly=1 のとき)。打つたびに和音全体を最大 10ms 遅らせる(ロール・連打で、音の高さと打つ間隔の組み合わせによって起きる倍音の打ち消し合いをならす)。毎回同じばらつき
synth-va-param-vel_cutoff = 強弱でフィルターの開きを変える量(0〜100)。v が 15 より小さいほどフィルターを閉じ、弱い音をこもらせる(金管・弦のように強く鳴らすほど明るくなる)。v15 の音は変えない。100 なら v12 で約 1 オクターブ、v8 で約 2.2 オクターブ閉じる
synth-va-param-drive_type = drive の種類(tdrive_type と同じ値)
synth-va-param-expr = 表情(0〜100、既定 100 = 変えない)。音量・フィルターの開き・弓のノイズ(bow・scratch)を 1 つで動かす。弓の圧力や息の強さのように、%expr=値,音長 で音符をまたいでなめらかに動かす。50 で約 -12dB、0 で無音
synth-va-param-wt = ウェーブテーブルの表(0〜9：0 のこぎり↔矩形、1 パルス幅の掃引、2 母音、3 うなり、4 デジタル、5 オルガン、6 ガラス、7 FM 風、8 @wave で書いた波形、9 #wavetable で取り込んだ表)。@13 で使う
synth-va-param-wt_pos = 表の中の位置(0〜100)。LFO(lfo_dest 9)や %wt_pos=100,2 の時間変化で動かすと、ダブステップのうなりになる
synth-va-param-fm_uni = FM の声の数(1〜4、1 で今までと同じ 1 声)。ずらした FM の声を重ね、width で左右に広げる
synth-va-param-fm_det = FM のユニゾンのずらし(0〜100)。声どうしの音程の離れ方(最大で約 60 セント)
synth-va-param-fm_drift = FM のドリフト(0〜100、0 でなし)。声ごとに音程がゆっくり不規則に揺れて(最大で約 12 セント)、綺麗すぎる音をなじませる
synth-va-param-smp = サンプラーのスロット(0〜7)。@14 が鳴らす、set_sample で登録した録音を選ぶ
synth-va-param-smp_loop = サンプラーの繰り返し(0 で 1 回だけ、1 で録音の全体を繰り返す。録音にループ点があれば、これによらずループ点の間を繰り返す)
synth-va-param-smp_start = サンプラーの開始位置(0〜100%)。録音の頭を切る
synth-va-option-rrev_lead = 逆再生リバーブの先読み(0〜500 ミリ秒、0 でなし)。曲全体が先読みの 2 倍だけ遅れて鳴り始める（再生側が打ち消すので音の位置は変わらない）。rrev_len の最大値にもなる
synth-va-param-wt_warp = ウェーブテーブルの位相のゆがみ(0〜100、0 でなし)。位相を曲げて倍音を増やす
# 音色集の音色のうち、もとはプリセットとして足したもの（プリセットの一覧は音色集から作る）。キーは synth-va-library-<名前>
synth-va-library-trance_lead = 厚いスーパーソウのリード。1 オクターブ上の層を薄く重ね、2 小節かけてフィルターがゆっくり動く。低音を削ってベースと分け、コーラス・ディレイ・リバーブで広げる
synth-va-library-trance_pluck = フィルターが一瞬開いて閉じるプラック。アルペジオ向け
synth-va-library-arp_square = 細いパルスの短い音。チップチューン寄りのアルペジオ
synth-va-library-supersaw_pad = ゆっくり立ち上がる広いパッド。キックに合わせて沈む
synth-va-library-pwm_pad = パルス幅がゆっくり揺れるパッド（シンセウェーブ向け）。2 つ目の発振器を少しずらして重ねる
synth-va-library-trance_gate = 16 分音符で音量を刻むゲートのパッド（曲のテンポに合う）
synth-va-library-sub_bass = サイン波のサブベース。キックに合わせて沈む
synth-va-library-rolling_bass = キックの間を埋めるトランスのベース（鋸歯状波＋サブ）
synth-va-library-reese_bass = 2 つの鋸歯状波をずらして重ねた、うなるベース
synth-va-library-wobble_bass = 8 分音符でフィルターが開閉するうねるベース（曲のテンポに合う）
synth-va-library-kick = トランスのキック（o1 a 前後で鳴らす）
synth-va-library-kick_808 = 長く伸びる 808 系のキック。鳴らした高さが音程なので、ベースを兼ねられる
synth-va-library-snare = スネア
synth-va-library-clap = クラップ
synth-va-library-rim = リム(サイドスティック)
synth-va-library-cowbell = カウベル
synth-va-library-hat_closed = クローズのハイハット
synth-va-library-hat_open = オープンのハイハット
synth-va-library-ride = ライドシンバル
synth-va-library-shaker = シェイカー
synth-va-library-tambourine = タンバリン
synth-va-library-crash = クラッシュシンバル
synth-va-library-tom = タム（鳴らした高さが音程）
synth-va-library-fb_chord = future bass のワブルの和音。スーパーソウを 8 分音符で音量とフィルターを一緒に揺らし（曲のテンポに合う）、キックに合わせて深く沈む。和音 'c e g' で鳴らす
synth-va-library-fb_stab = future bass の明るい和音の刻み。出だしで少し上から滑り込み、キックに合わせて深く沈む
synth-va-library-kawaii_pluck = 頭で 1 オクターブ上から跳ねる、細いパルスのかわいいプラック
synth-va-library-kawaii_pluck_thick = 厚みを足して粒立ちを丸めたかわいいプラック（1 オクターブ下の層とコーラスつき）
synth-va-library-kawaii_pluck_sine = 同じ高さのサイン波を重ねて、芯と丸みを足したかわいいプラック
synth-va-library-pitch_drop_lead = 1 オクターブ上から落ちてくるスーパーソウのリード（pdecay で落ちる速さ）
synth-va-library-music_box = オルゴール（FM、3.5 倍の比で金属的な響き）。高い音域（o6 前後）で
synth-va-library-fm_bell = 長く響くベル（FM）
synth-va-library-mallet = 叩いた瞬間だけ明るいマレット（FM）
synth-va-library-e_piano = 柔らかいエレピ（FM）。和音で
synth-va-library-vocal_lead = 声のようなリード（フォルマント）。母音が 2 小節でゆっくり揺れる。%vowel で母音を変える
synth-va-library-vocal_chop = 短く切ったボーカルチョップの代わり（フォルマント、高めの声）。%vowel=値 で母音を音ごとに変える
synth-va-library-violin = ヴァイオリン(細かい胴の共鳴・共鳴弦・弓の位置と圧の揺らぎ。ノイズは足さない)。ビブラートは伸ばした音のうちに深くなる。つないだ音(&)は滑らかに移る
synth-va-library-violin_double = ヴァイオリンの重音(ポリフォニック)。'd a'2 のように和音で書くと、音ごとに少しずれて鳴る。2 本の弦を同時に弾く感じに、弓の音を強め、胴の響きを少し抑え、左右に広げてある
synth-va-library-viola = ヴィオラ(ヴァイオリンより大きな胴と低い調弦の共鳴弦で、少し暗い音)。つないだ音(&)は滑らかに移る
synth-va-library-cello = チェロ(大きな胴と共鳴弦、ゆっくりしたビブラート)。o2〜o4 で。つないだ音(&)は滑らかに移る
synth-va-library-string_section = 弦の合奏(ポリフォニック、音ごとのばらつき)。和音の一部を変えると、変えた音だけが新しく鳴る(ディヴィジ)
synth-va-library-violin_section = ヴァイオリン 8 人のセクション(violin の音作りで、奏者ごとに出だし・音程・ビブラートが違う合奏)
synth-va-library-pizzicato = ピチカート(弦をはじく短い音、ポリフォニック)
synth-va-library-fb_bass = 2 つの鋸歯状波をずらしたベースにサブを足し、キックに合わせて沈む
synth-va-library-noise_riser = ノイズのライザー。曲の中で %cutoff=120,%3840 のようにフィルターを開いて盛り上げる
synth-va-library-grain_chop = colour bass の刻んだコード(グラニュラー)。短い粒を鳴らしている音の高さに合わせて並べ、ブザーのような音程感のある質感にする。'c e g' のような和音で刻む(粒は 1 音目に合わせる)
synth-va-library-grain_buzz = grain_chop を明るく歪ませたもの。粒の中の高さを上げてフォルマントを明るくし、トラック単位の歪みをかける
synth-va-library-grain_sparkle = コードの粒のきらめき(グラニュラー)。粒の高さを add9 のコードの音から 3 オクターブ上まで散らし、音量とタイミングをばらしてまたたかせる。和音を伸ばして使う
synth-va-library-grain_glitter = grain_sparkle より細かい粒(10ms)で、5 度の積み重ねを 4 オクターブまで散らす。チリチリした高いきらめき
synth-va-library-grain_arp = 拍に合わせた粒のアルペジオ(グラニュラー)。1 音を伸ばすと、8 分音符ごとにメジャーコードの音を上がっていく
synth-va-library-grain_cloud = アンビエントの粒の雲(グラニュラー)。少し前の音を、位置・高さ・向き・タイミングをばらした粒で重ねる。%gr_freeze=1 で凍らせて伸ばせる
synth-va-library-grain_haze = 長い粒(200ms)を 1 オクターブ上で大きくばらした、かすみのようなパッド(グラニュラー)
synth-va-library-guitar_cab = ギターアンプのキャビネット(EQ だけ)。80Hz より下を削り、400Hz をへこませ、2.5kHz を持ち上げ、5kHz より上を削る。歪ませた音色のあとに足す
synth-va-library-dist_guitar = ディストーションギター。ずらした 2 つの鋸歯状波を真空管風のトラック単位の歪み(2 倍のレート)に通し、キャビネットの EQ をかける。'c g' のようなパワーコードで
synth-va-library-palm_guitar = パームミュートのギター。短く切れる歪みで、刻みのリフに
synth-va-knob-bright = 明るさ
synth-va-knob-bright-help = フィルターの開き具合(cutoff)と、音の頭で開く量(fenv)
synth-va-knob-thick = 厚み
synth-va-knob-thick-help = スーパーソウのずれ(detune)・声の数(voices)とコーラス(cho)
synth-va-knob-attack = 立ち上がり
synth-va-knob-attack-help = 音量の立ち上がり(attack)。上げるほど柔らかく、下げるほど鋭い
synth-va-knob-tail = 余韻
synth-va-knob-tail-help = 音を離してからの消え方(release)と、鳴っている間の減り方(decay)
synth-va-knob-space = 広がり
synth-va-knob-space-help = 左右の広がり(width)とリバーブ(rev)
synth-va-knob-drive = 歪み
synth-va-knob-drive-help = 歪み(drive)。綺麗すぎて浮く音に倍音を足す
synth-va-knob-tape = テープ
synth-va-knob-tape-help = テープのゆらぎ・揺れ・飽和の量(tape)
synth-va-knob-fold = 折り返し
synth-va-knob-fold-help = ウェーブフォルダーの量(fold)。明るく金属的な倍音を足す
synth-va-knob-rot = ロータリー
synth-va-knob-rot-help = ロータリースピーカーの量(rot)
synth-va-knob-comb = コム
synth-va-knob-comb-help = コムフィルターの量(comb)。音程のある、こもった共鳴を足す

# 音色集（#include "@va/<ファイル>"）の音色。キーは synth-va-library-<名前>
synth-va-library-saw_lead = 2 つの鋸歯状波を少しずらした素直なリード。旋律をはっきり聞かせる
synth-va-library-square_lead = 矩形波の軽いリード。チップチューン寄りの旋律に
synth-va-library-superpulse_lead = スーパーパルスの厚いリード。パルス幅を少し揺らし、スーパーソウより硬く明るい
synth-va-library-superpulse_chip = 細い矩形波を 3 声だけ少しずらして重ねた、チップチューン風のリード
synth-va-library-wt_saw_lead = ウェーブテーブルのリード。鳴り始めにのこぎり波から矩形波へ移る（wt_pos を 0 から 100 へ動かす）
synth-va-library-wt_vowel_lead = 母音のような表を使うウェーブテーブルのリード。鳴り始めに明るい位置へ滑る
synth-va-library-wt_pwm_lead = パルス幅が変わる表の位置を LFO（@13 と lfo_dest=9）でゆっくり動かす、動きのある厚いリード
synth-va-library-wt_organ_lead = ドローバーオルガンの表を 1 声で鳴らす素直なリード
synth-va-library-wt_fm_lead = FM のような明るい表。鳴らしたあとに開いていくきらびやかなリード
synth-va-library-wm_morph_lead = 波形メモリの派生（MORPH）：三角・のこぎり・矩形・細いパルスの 4 枚を、2 小節で 1 周する LFO で行き来するリード
synth-va-library-wm_warp_pad = 波形メモリの派生（WARP）：サインと母音のような波形の 2 枚の間を、ゆっくり揺れるパッド（7 声）
synth-va-library-wm_adsar_pluck = 波形メモリの派生（ADSAR）：エンベロープで、硬い階段の波形からサインへ明るさが下がるプラック（lofi）
synth-va-library-wm_time_keys = 波形メモリの派生（TIME）：8 分音符ごとに 4 枚の波形を順に切り替える鍵盤（lofi）
synth-va-library-wm_lofi_bass = 8 ビットの波形メモリらしい、矩形とのこぎりの間の硬いベース（lofi）
synth-va-library-lay_cinema_pad = 3 層：厚いスーパーソウに、揺れるウェーブテーブルのボディと高域の空気を重ねた広いパッド
synth-va-library-lay_dust_texture = 3 層：揺れるウェーブテーブルに、1 オクターブ上の粒のきらめきと、ゆっくり動く帯域のノイズを重ねたテクスチャ
synth-va-library-lay_hybrid_lead = 3 層：スーパーソウに 1 オクターブ下の矩形と、鳴り始めだけの FM のアタックを重ねた太いリード
synth-va-library-lay_tine_keys = 3 層：FM の鍵盤にサインのボディを重ね、強く弾いたとき（v9 から）だけ 1 オクターブ上のベルが加わる
synth-va-library-lay_split_bass = 3 層：鋸歯状波の中域に、サインのサブとノイズの頭を重ねたベース（中域とサブを別に作る）
synth-va-library-phys_clean_guitar = 物理モデルの弦のクリーンギター（ピックで弾く。アコースティックギターの胴、ポリフォニック）
synth-va-library-phys_mute_guitar = 物理モデルの弦のミュートしたギター（手のひらで弦に触れた短い音。強く弾くと少し開く）
synth-va-library-phys_harmonics = 物理モデルの弦の自然ハーモニクス（弦の中央に触れて 1 オクターブ上の倍音だけが鳴る）
synth-va-library-lay_string_guitar = 2 層：物理モデルの弦のクリーンギターに、柔らかいスーパーソウのパッドを重ねる
synth-va-library-phys_finger_bass = 物理モデルの弦の指弾きのベース（丸い頭と少しの張り）
synth-va-library-phys_harp = 物理モデルの弦のハープ（弦の中央を指で弾く丸い音。響板の胴、ポリフォニック）
synth-va-library-phys_koto = 物理モデルの弦の琴風の音（駒の近くを爪で弾く硬く明るい音、ゆっくりうなる）
synth-va-library-phys_pluck_bell = 物理モデルの弦を打って鳴らすベル（強い非調和性の金属的な倍音、ポリフォニック）
synth-va-library-phys_flute = ノイズで鳴らす管のフルート（管とジェット。息の音と遅れて掛かるビブラート）
synth-va-library-saw_pluck = フィルターが一瞬開いて閉じる鋸歯状波のプラック。16 分のアルペジオ向け
synth-va-library-soft_pad = ゆっくり立ち上がる柔らかいパッド。全音符の和音で背景に
synth-va-library-superpulse_pad = パルス幅がゆっくり揺れるスーパーパルスのパッド。和音で背景に
synth-va-library-pluck_bass = フィルターで頭を立てたベース。サブオシレーターで低音を足し、8 分のリフ向け
synth-va-library-square_bass = 矩形波のベース。少し丸めてサブオシレーターを足した、輪郭の分かるベース
synth-va-library-superpulse_bass = 矩形波を 3 声少しずらして重ね、サブを厚くした太く暗めのチップチューン風のベース。低域がぼやけないよう左右には広げない
synth-va-library-saw_stab = 2 つの鋸歯状波を重ねた短めの和音。フィルターで頭を立て、和音のリズムを刻む
synth-va-library-glass_bell = FM のガラスのようなベル。少し歪ませて倍音を足し、綺麗すぎて浮かないようにした
synth-va-library-soft_keys = FM の柔らかいエレピ。和音でも単音でも使える
synth-va-library-ah_voice = 「あ」の母音の声のような音。フォルマントをゆっくり揺らす
synth-va-library-deep_kick = 808 風の深いキック。少し歪ませて小さいスピーカーでも聞こえるようにした
synth-va-library-crunch_snare = 歪ませて芯を太くしたスネア
synth-va-library-room_clap = 部屋の響きを付けたクラップ
synth-va-library-tick_hat = ごく短いクローズのハイハット。8 分・16 分の刻みに
synth-va-library-wide_crash = 長く伸びて響くクラッシュ。小節の頭に
synth-va-library-short_crash = 短めに散るクラッシュ。細かい刻みの合間に
synth-va-library-low_tom = 低めのタム。フィルに
synth-va-library-punch_tom = 歪みを足した、短く硬いタム。フィルに
synth-va-library-timpani = ティンパニ（中くらいの撥。鳴らした高さが音程で、ロールでも鳴りが途切れない）
synth-va-library-timpani_hard = 硬い撥のティンパニ。輪郭がはっきりして、打った瞬間が明るい
synth-va-library-timpani_soft = 柔らかい撥のティンパニ。丸く、低い「ドン」が多く、余韻が長い
synth-va-library-trumpet = トランペット(ブラッシーで強く吹くと明るく割れ、出だしに軽いしゃくり上げ)
synth-va-library-horn = ホルン(暗く柔らかく、ゆっくり明るくなる)
synth-va-library-trombone = トロンボーン(強く吹くとバリッと割れる。少し歪ませた太い音)
synth-va-library-tuba = チューバ(1 オクターブ下を重ねた低い金管)
synth-va-library-brass_section = 金管のセクション(スーパーソウの合奏。和音は音ごとに鳴る)
synth-va-library-mute_trumpet = ハーモンミュートのトランペット(細く鋭い。ジャズ・スパイ映画)
synth-va-library-plunger_trombone = プランジャーミュートのトロンボーン(%bmute_open を動かしてワウ。軽いグロウル)
synth-va-library-spy_brass = スパイ映画・劇伴向けの強いセクション(強く割れ、離すと半オクターブ落ちる)
synth-va-library-trumpet_section = トランペット 3 人のセクション(奏者ごとに出だし・音程・位置が少しずつ違う)
synth-va-library-horn_section = ホルン 4 人のセクション(柔らかく広がる合奏)
synth-va-library-trombone_section = トロンボーン 3 人のセクション
synth-va-library-sweep_up = 呼んだところから 4 小節かけてフィルターが開くノイズの上昇。展開の前に
synth-va-library-down_sweep = 呼んだところから 4 小節かけてフィルターが閉じるノイズの下降。盛り上がりの後の落ちに

# 組み込みの音色集のファイルのコメントの行（MCP の get_tones で本文を表示の言語にするとき差し替える）。キーは synth-<音源>-tonefile-<ファイル>-<何番目のコメントか>。日本語はファイルのコメントと同じにする
synth-va-tonefile-all-1 = va の音色集をまとめて読む（#include "@va/all"）
synth-va-tonefile-bass-1 = va の音色集：ベース（#include "@va/bass"）。o2 前後で使う
synth-va-tonefile-bass-2 = 3 層：鋸歯状波の中域＋サインのサブ＋ノイズの頭
synth-va-tonefile-bell-1 = va の音色集：ベル（#include "@va/bell"）。o5 前後の単音の旋律で使う
synth-va-tonefile-chord-1 = va の音色集：和音（#include "@va/chord"）。和音のリズムで使う
synth-va-tonefile-chord-2 = future bass 向け（kawaii future bass の見本は songs/va/demo_future_bass.mml）
synth-va-tonefile-chord-3 = グラニュラー：colour bass の刻んだコード（粒を鳴らしている音の高さに合わせて並べる）
synth-va-tonefile-chord-4 = trance_gate は 16 分音符で音量を刻むゲートのパッド（和音を伸ばして使う）
synth-va-tonefile-chord-5 = グラニュラー：拍に合わせた粒のアルペジオ（1 音か和音を伸ばして使う）
synth-va-tonefile-crash-1 = va の音色集：クラッシュ（#include "@va/crash"）
synth-va-tonefile-drums-1 = va の音色集のドラムをまとめて読む（#include "@va/drums"）
synth-va-tonefile-fx-1 = va の音色集：展開の効果音（#include "@va/fx"）
synth-va-tonefile-fx-2 = noise_riser は帯域を絞ったノイズ。曲の側で %cutoff=120,%7680 のようにフィルターを動かして盛り上げる
synth-va-tonefile-fx-3 = sweep_up は呼んだところから 4 小節（全音符 4 つ）かけてフィルターが開くノイズ
synth-va-tonefile-fx-4 = down_sweep は呼んだところから 4 小節かけてフィルターが閉じるノイズ（盛り上がりの後の落ち）
synth-va-tonefile-fx-5 = saw_riser は呼んだところから 4 小節かけてフィルターが開くスーパーソウ（音程のある上昇）
synth-va-tonefile-guitar-1 = va の音色集：ギター（#include "@va/guitar"）。o3〜o5 の旋律とリフで使う。歪ませた音と、ほかの歪ませた音色の後に足すキャビネットの EQ
synth-va-tonefile-hat-1 = va の音色集：ハイハットとライド（#include "@va/hat"）
synth-va-tonefile-keys-1 = va の音色集：鍵盤（#include "@va/keys"）。和音と単音で使う
synth-va-tonefile-keys-2 = 3 層：FM の鍵盤＋サインのボディ＋強く弾いたときだけ鳴る 1 オクターブ上のベル（v9 から）
synth-va-tonefile-kick-1 = va の音色集：キック（#include "@va/kick"）
synth-va-tonefile-lead-1 = va の音色集：リード（#include "@va/lead"）。o5 前後で使う
synth-va-tonefile-lead-2 = 3 層：スーパーソウ＋1 オクターブ下の矩形＋鳴り始めだけの FM のアタック
synth-va-tonefile-pad-1 = va の音色集：パッド（#include "@va/pad"）。和音で使う
synth-va-tonefile-pad-2 = グラニュラー：コードの粒のきらめき（粒の高さをコードの音から選ぶ）
synth-va-tonefile-pad-3 = グラニュラー：アンビエントの雲
synth-va-tonefile-pad-4 = 3 層：スーパーソウ＋ウェーブテーブルのボディ＋高域の空気のノイズ
synth-va-tonefile-pad-5 = 3 層のテクスチャ：揺れるウェーブテーブル＋1 オクターブ上の粒＋ゆっくり動く帯域のノイズ
synth-va-tonefile-pluck-1 = va の音色集：プラック（#include "@va/pluck"）。アルペジオ向け
synth-va-tonefile-snare-1 = va の音色集：スネアとクラップ（#include "@va/snare"）
synth-va-tonefile-strings-1 = va の音色集：弦楽器（#include "@va/strings"）。胴の共鳴・共鳴弦・弓の位置と揺らぎ。旋律と合奏で使う
synth-va-tonefile-tom-1 = va の音色集：タム（#include "@va/tom"）
synth-va-tonefile-perc-1 = va の音色集：音程のある打楽器（#include "@va/perc"）
synth-va-tonefile-brass-1 = va の音色集：金管（#include "@va/brass"）
synth-va-tonefile-vocal-1 = va の音色集：声（#include "@va/vocal"）。o5 前後の旋律で使う
synth-va-param-fmx_ops = FM(@15)のオペレーターの本数(2〜6)
synth-va-param-fmx_algo = FM(@15)のアルゴリズム。2 本：0 = 2 が 1 を変調、1 = 両方が鳴る。3 本：0 = 3 > 2 > 1、1 = 2 と 3 が 1 を変調、2 = 3 が 2 を変調して 1 と 2 が鳴る、3 = 3 本とも鳴る。4 本（0〜7）：0 = 4 > 3 > 2 > 1、1 = (4+3) > 2 > 1、2 = 4 と (3 > 2) が 1 を変調、3 = (4 > 3) と 2 が 1 を変調、4 = 4 > 3 と 2 > 1 の 2 組が鳴る、5 = 4 が 3・2・1 を変調、6 = 4 が 3 を変調して 1〜3 が鳴る、7 = 4 本とも鳴る。5 本（0〜7）と 6 本（0〜63。32〜63 は DX7 の 1〜32 番）は取扱説明書の表のとおり。1 本目は必ず主のキャリアで、番号の大きいオペレーターが上段
synth-va-param-fmx_fb = FM(@15)の最後の変調側の帰還(%)。大きいほど鋸歯状波のような倍音が増え、ざらつく
synth-va-param-fmx1_ratio = FM(@15)のオペレーター1の周波数の比(0.01 単位。100 = 鳴らした高さと同じ)。350 のような半端な比でベルの響き
synth-va-param-fmx1_level = FM(@15)のオペレーター1の音量(変調するときは変調の深さ、鳴るときは音量)
synth-va-param-fmx1_env = FM(@15)のオペレーター1の出だしで足す量。fmx1_decay で減衰する。高い倍音から消える余韻になる
synth-va-param-fmx1_decay = FM(@15)のオペレーター1の出だしの量の減衰の速さ(1〜500、0.01 秒単位。小さいほど速い)
synth-va-param-fmx1_det = FM(@15)のオペレーター1の音程のずれ(100 = なし、1 = 1 セント)
synth-va-param-fmx2_ratio = FM(@15)のオペレーター2の周波数の比(0.01 単位。100 = 鳴らした高さと同じ)。350 のような半端な比でベルの響き
synth-va-param-fmx2_level = FM(@15)のオペレーター2の音量(変調するときは変調の深さ、鳴るときは音量)
synth-va-param-fmx2_env = FM(@15)のオペレーター2の出だしで足す量。fmx2_decay で減衰する。高い倍音から消える余韻になる
synth-va-param-fmx2_decay = FM(@15)のオペレーター2の出だしの量の減衰の速さ(1〜500、0.01 秒単位。小さいほど速い)
synth-va-param-fmx2_det = FM(@15)のオペレーター2の音程のずれ(100 = なし、1 = 1 セント)
synth-va-param-fmx3_ratio = FM(@15)のオペレーター3の周波数の比(0.01 単位。100 = 鳴らした高さと同じ)。350 のような半端な比でベルの響き
synth-va-param-fmx3_level = FM(@15)のオペレーター3の音量(変調するときは変調の深さ、鳴るときは音量)
synth-va-param-fmx3_env = FM(@15)のオペレーター3の出だしで足す量。fmx3_decay で減衰する。高い倍音から消える余韻になる
synth-va-param-fmx3_decay = FM(@15)のオペレーター3の出だしの量の減衰の速さ(1〜500、0.01 秒単位。小さいほど速い)
synth-va-param-fmx3_det = FM(@15)のオペレーター3の音程のずれ(100 = なし、1 = 1 セント)
synth-va-param-fmx4_ratio = FM(@15)のオペレーター4の周波数の比(0.01 単位。100 = 鳴らした高さと同じ)。350 のような半端な比でベルの響き
synth-va-param-fmx4_level = FM(@15)のオペレーター4の音量(変調するときは変調の深さ、鳴るときは音量)
synth-va-param-fmx4_env = FM(@15)のオペレーター4の出だしで足す量。fmx4_decay で減衰する。高い倍音から消える余韻になる
synth-va-param-fmx4_decay = FM(@15)のオペレーター4の出だしの量の減衰の速さ(1〜500、0.01 秒単位。小さいほど速い)
synth-va-param-fmx4_det = FM(@15)のオペレーター4の音程のずれ(100 = なし、1 = 1 セント)
synth-va-library-fmx_bell = 整数倍でない倍音を重ね、高い倍音から消えていくベル(多オペレーター FM @15)
synth-va-library-fmx_epiano = 出だしに短いタイン音があり、胴が少しずれた電気ピアノ(4 オペレーター FM @15)
synth-va-library-fmx_brass = 出だしで明るさが開いて落ち着く、ブラス風のリード(2 オペレーター FM @15 と帰還)
synth-va-param-fmx5_ratio = FM(@15)のオペレーター5の周波数の比(0.01 単位。100 = 鳴らした高さと同じ)。350 のような半端な比でベルの響き
synth-va-param-fmx5_level = FM(@15)のオペレーター5の音量(変調するときは変調の深さ、鳴るときは音量)
synth-va-param-fmx5_env = FM(@15)のオペレーター5の出だしで足す量。fmx5_decay で減衰する。高い倍音から消える余韻になる
synth-va-param-fmx5_decay = FM(@15)のオペレーター5の出だしの量の減衰の速さ(1〜500、0.01 秒単位。小さいほど速い)
synth-va-param-fmx5_det = FM(@15)のオペレーター5の音程のずれ(100 = なし、1 = 1 セント)
synth-va-param-fmx6_ratio = FM(@15)のオペレーター6の周波数の比(0.01 単位。100 = 鳴らした高さと同じ)。350 のような半端な比でベルの響き
synth-va-param-fmx6_level = FM(@15)のオペレーター6の音量(変調するときは変調の深さ、鳴るときは音量)
synth-va-param-fmx6_env = FM(@15)のオペレーター6の出だしで足す量。fmx6_decay で減衰する。高い倍音から消える余韻になる
synth-va-param-fmx6_decay = FM(@15)のオペレーター6の出だしの量の減衰の速さ(1〜500、0.01 秒単位。小さいほど速い)
synth-va-param-fmx6_det = FM(@15)のオペレーター6の音程のずれ(100 = なし、1 = 1 セント)
synth-va-param-mute = ブリッジミュートの量（0〜100、既定 0）。音ごとにフィルターを閉じ、減衰と消えるまでを短くする
synth-va-param-mute_vel = 強く弾いた音（v が大きい音）がミュートから逃れる度合い（0〜100、既定 0）。刻みの中のアクセントの音だけを開ける
synth-va-param-nharm = ギターのハーモニクス（0〜3、既定 0）。1 = 12 フレット（2 倍）、2 = 7 フレット（3 倍）、3 = 5 フレット（4 倍）。開放弦の高さで書くと、その倍音が鳴る
synth-va-param-nharm_mix = ハーモニクスの帯域と元の音の混ぜ具合（0〜100、既定 100）
synth-va-param-fbk = アンプのフィードバックの量（0〜100、既定 0）。伸ばした音の 1 オクターブ上の倍音が、歪みの前でゆっくり育つ
synth-va-param-fbk_time = フィードバックが育ち始めるまでの時間（ミリ秒、50〜4000、既定 800）
synth-va-param-add_n = 加算合成(@16)の倍音の数(1〜32、既定 16)。高い音ではナイキストの手前で自動的に減る
synth-va-param-add_tilt = 加算合成(@16)の音量の傾き(dB/オクターブ、0〜24、既定 6)。大きいほど高い倍音が弱く、こもる
synth-va-param-add_decay = 加算合成(@16)の基本の倍音の減衰の長さ(0.1 秒単位、1〜255、既定 40 = 4 秒)。音量エンベロープ(decay・sustain)とは別にかかる
synth-va-param-add_dtilt = 加算合成(@16)で高い倍音ほど速く消える度合い(0〜100、既定 50。50 で倍音の次数 n に反比例、0 で全部同じ長さ)
synth-va-param-add_inh = 加算合成(@16)の倍音のずれ(非調和性、0〜100、既定 8)。大きいほど高い倍音が高くずれ、金属的で弦楽器らしくなる
synth-va-param-add_hammer = 加算合成(@16)のハンマーの打つ位置(弦の長さの %、0〜50、既定 12。0 で効かない)。その位置が節になる倍音が弱まる
synth-va-param-add_after = 加算合成(@16)の二段減衰の余韻の割合(0〜100、既定 0)。大きいほど最初は速く消え、あとに長い余韻が残る
synth-va-param-add_key = 加算合成(@16)の音域ごとの減衰の変化(0〜100、既定 0)。大きいほど低い音は長く、高い音は短く響く(100 で 1 オクターブ上がるごとに長さが半分)
synth-va-param-add_fund = 加算合成(@16)の基音の持ち上げ(dB、0〜24、既定 0)。傾き add_tilt で高い倍音を落としても、基音だけを強いまま残す(澄んだ、サイン波に近い音)
synth-va-param-add_thump = 加算合成(@16)の底打ち音の量(0〜100、既定 0)。打鍵の瞬間に低域のノイズを鳴らし、約 0.1 秒で減らす。ピアノの鍵盤やハンマーの「ドスッ」という音
synth-va-param-add_thump_hz = 加算合成(@16)の底打ち音の中心の周波数(Hz、20〜400、既定 80)。低いほど重く、高いほどコツッとした音
synth-va-param-add_even = 加算合成(@16)の偶数倍音(2・4・6…倍)の持ち上げ(dB、0〜24、既定 0)。ピアノのように 2・4 倍音が豊かな音にする
synth-va-param-add_vel = 加算合成(@16)の強さ連動(0〜100、既定 0)。音量 v が小さい音ほど高い倍音を減らしてこもらせ、底打ち音も小さくする。強く弾くと明るく、弱く弾くと柔らかくなる(v15 のときは変わらない)
synth-va-param-add_thump_var = 加算合成(@16)の底打ち音の音ごとのばらつき(0〜100、既定 0)。大きいほど、音ごとに底打ち音の強さが変わる(決まった乱数。同じ曲は毎回同じ音になる)
synth-va-param-add_click = 加算合成(@16)の打鍵の粒(0〜100、既定 0)。打鍵の瞬間にだけ約 2〜6kHz の短いノイズ(約 10ms)を足し、出だしに粒を作る
synth-va-param-add_body = 加算合成(@16)の響板の共鳴(0〜100、既定 0)。音の高さによらず決まった周波数(200〜500Hz と 1kHz 付近を持ち上げ、4kHz 付近を凹ませる)を変える。楽器の箱が鳴る感じを足す
synth-va-param-add_beat = 加算合成(@16)の倍音ごとのうなり(0〜100、既定 0)。倍音ごとに別々の速さ・位相で音量がゆっくり波打ち、複数の弦が混ざった複雑な響きにする
synth-va-param-add_strike = 加算合成(@16)の打弦の立ち上がり(0〜100、既定 0)。打った直後の約 30ms だけ高い倍音を強くし、ハンマーが弦に当たる瞬間の硬さを作る
synth-va-param-add_lev = 加算合成(@16)の音域ごとの音量の補正(0〜100、既定 50 = 補正なし)。大きいほど高い音を大きく、小さいほど高い音を小さくする(1 オクターブあたり ±10dB まで)。低い音から高い音へ移るときの音量の飛びをそろえる
synth-va-param-pedal = ダンパーペダル(0〜1、既定 0)。1 で踏み、踏んでいる間は離した音も消えずに鳴り続け、0 に戻すと離す。同時に持てる音は 16
synth-va-param-poly_norm = 重ねた音の大きさのそろえ方(0〜100、既定 100)。100 で重ねた数の平方根で割り、0 で割らない(ペダルで音が溜まるピアノは小さめにする)。ポリフォニックのみ
synth-va-param-add_tilt_key = 加算合成(@16)の音域による倍音の傾きの変化(0〜100、既定 50＝変えない)。大きいほど、高い音で傾きが急に(純音に近く)、低い音でゆるやかに(倍音が豊かに)なる。高い側は 1 オクターブあたり (値−50)×0.2dB、低い側はその 1/4
synth-va-param-add_inh_key = 加算合成(@16)の音域による非調和性の変化(0〜100、既定 50＝変えない)。大きいほど、高い音で倍音のずれが大きく、低い音で小さくなる。1 オクターブあたり 2^((値−50)/25) 倍
synth-va-param-mod1_src = モジュレーションのスロット1のソース。0 = なし、1 = LFO 1、2 = LFO 2、3 = 音量のエンベロープ、4 = フィルターのエンベロープ、5 = 強弱(v)、6 = 鍵盤の高さ(C4 が 0)、7 = 音ごとの乱数、8 = 表情(expr)、9 = 汎用のエンベロープ 1(menv1)、10 = 汎用のエンベロープ 2(menv2)、11 = ステップ変調(step_*)、12 = 多段エンベロープ(mseg_*)。ポリフォニックでは 3・4・9・10・12 を音ごとに持つ
synth-va-param-mod1_dst = スロット1の行き先(lfo_dest と同じ。0〜19)
synth-va-param-mod1_amt = スロット1の深さ。100 = 効かない、200 = +100%、0 = -100%
synth-va-param-mod2_src = モジュレーションのスロット2のソース。0 = なし、1 = LFO 1、2 = LFO 2、3 = 音量のエンベロープ、4 = フィルターのエンベロープ、5 = 強弱(v)、6 = 鍵盤の高さ(C4 が 0)、7 = 音ごとの乱数、8 = 表情(expr)、9 = 汎用のエンベロープ 1(menv1)、10 = 汎用のエンベロープ 2(menv2)、11 = ステップ変調(step_*)、12 = 多段エンベロープ(mseg_*)。ポリフォニックでは 3・4・9・10・12 を音ごとに持つ
synth-va-param-mod2_dst = スロット2の行き先(lfo_dest と同じ。0〜19)
synth-va-param-mod2_amt = スロット2の深さ。100 = 効かない、200 = +100%、0 = -100%
synth-va-param-mod3_src = モジュレーションのスロット3のソース。0 = なし、1 = LFO 1、2 = LFO 2、3 = 音量のエンベロープ、4 = フィルターのエンベロープ、5 = 強弱(v)、6 = 鍵盤の高さ(C4 が 0)、7 = 音ごとの乱数、8 = 表情(expr)、9 = 汎用のエンベロープ 1(menv1)、10 = 汎用のエンベロープ 2(menv2)、11 = ステップ変調(step_*)、12 = 多段エンベロープ(mseg_*)。ポリフォニックでは 3・4・9・10・12 を音ごとに持つ
synth-va-param-mod3_dst = スロット3の行き先(lfo_dest と同じ。0〜19)
synth-va-param-mod3_amt = スロット3の深さ。100 = 効かない、200 = +100%、0 = -100%
synth-va-param-mod4_src = モジュレーションのスロット4のソース。0 = なし、1 = LFO 1、2 = LFO 2、3 = 音量のエンベロープ、4 = フィルターのエンベロープ、5 = 強弱(v)、6 = 鍵盤の高さ(C4 が 0)、7 = 音ごとの乱数、8 = 表情(expr)、9 = 汎用のエンベロープ 1(menv1)、10 = 汎用のエンベロープ 2(menv2)、11 = ステップ変調(step_*)、12 = 多段エンベロープ(mseg_*)。ポリフォニックでは 3・4・9・10・12 を音ごとに持つ
synth-va-param-mod4_dst = スロット4の行き先(lfo_dest と同じ。0〜19)
synth-va-param-mod4_amt = スロット4の深さ。100 = 効かない、200 = +100%、0 = -100%
synth-va-param-fattack = フィルターのエンベロープの立ち上がり(10ms 単位、0〜255、既定 0)。0 で音の出だしに即座に開く。上げるとゆっくり開く(スウェル)
synth-va-param-fsustain = フィルターのエンベロープの保持(%、既定 0)。fdecay で閉じていく先の開き。0 で最後まで閉じる
synth-va-param-frelease = 音を離してからフィルターが閉じる速さ(10ms 単位、既定 0)。0 は離しても fdecay のまま閉じ続ける
synth-va-param-menv1_attack = 汎用のエンベロープ 1 の立ち上がり(10ms 単位、0 で即座)。行き先は持たず、mod*_src = 9 でスロットのソースに選ぶ
synth-va-param-menv1_decay = 汎用のエンベロープ 1 の減衰(10ms 単位)。menv1_sustain へ近づく速さ
synth-va-param-menv1_sustain = 汎用のエンベロープ 1 の保持(%、既定 0)
synth-va-param-menv1_release = 汎用のエンベロープ 1 の余韻(10ms 単位)。音を離してから 0 へ戻る速さ
synth-va-param-menv2_attack = 汎用のエンベロープ 2 の立ち上がり(10ms 単位、0 で即座)。mod*_src = 10 でスロットのソースに選ぶ
synth-va-param-menv2_decay = 汎用のエンベロープ 2 の減衰(10ms 単位)。menv2_sustain へ近づく速さ
synth-va-param-menv2_sustain = 汎用のエンベロープ 2 の保持(%、既定 0)
synth-va-param-menv2_release = 汎用のエンベロープ 2 の余韻(10ms 単位)。音を離してから 0 へ戻る速さ
synth-va-param-sync = 2つ目の発振器のハードシンク(0 = なし、1 = あり)。1 つ目の発振器の音符の高さの 1 周ごとに、2つ目の発振器の位相を頭へ戻す。sync_pitch を上げると倍音の多い、掃引できるリードの音になる
synth-va-param-sync_pitch = ハードシンクのときの 2つ目の発振器の高さの上げ幅(半音、0〜48、既定 0)。sync を 1 にしたときだけ効く。LFO・スロットの行き先 15 で動かせる
synth-va-param-ring = リングモジュレーション(%、既定 0)。2つ目の発振器に、1 つ目の発振器の音を掛けた金属的な響き(ベル・うなるリード)を混ぜる割合。osc2 を選び、音量は osc2_mix で決める
synth-va-param-osc2_voices = 2つ目の発振器を重ねる数(1〜7、既定 1)。1 で今までと同じ。width で左右に広がる
synth-va-param-osc2_det = 重ねた 2つ目の発振器の音程のずれ(0〜100、既定 30。detune と同じ目盛り)
synth-va-param-noise = 発振器に重ねるノイズの量(%、既定 0)。フィルターと音量のエンベロープを通る。ドラムでは効かず、和音では音ごとには重ねない。LFO・スロットの行き先 16 で動かせる
synth-va-param-noise_tone = ノイズの層の明るさ(0〜100、既定 100)。100 でホワイトノイズ、下げるほど暗くなる
synth-va-library-grand_piano = 加算合成(@16)のグランドピアノ。32 倍音・3 本のユニゾン・打鍵の底打ちと粒・響板の共鳴・強さ連動つき。ホールの残響は曲の先頭の #synth va に rev_size=100 rev_pre=55 rev_damp=80 rev_low=60 を書く
synth-va-library-phys_dulcimer = 物理モデルの弦(@17)のハンマーダルシマー。細い金属弦をハンマーで弦の 7 分の 1 あたりで打ち、高い倍音が少し上へずれた金属らしい響きにした。少しずつ音程をずらした 3 本の弦を重ね、1 本は爪で弾いたような明るい出だしを足す。打った瞬間の音は真ん中にまとまり、ホールの響きで左右へ広がり、16 分音符ぶん遅れた短い反響が続く(反響の間隔 dly_steps は音源全体の設定)。打つ時刻を少しばらし(hum_time)、同じ音は鳴っている弦を打ち直すので(poly_restrike)、ロールでも音がきれいに重なり、途中で途切れない。打った直後に少し下がってから響き、ダンパーペダルを踏んだままで、離した音も響いて重なる(響きを切るときは %pedal=0)
synth-va-library-punch_kick = 808 系の短いキック。出だしの高さが一瞬上から落ち、アタックが強い
synth-va-library-dist_kick = 強く歪ませた 808 系のキック。ハードな曲向け
synth-va-library-syn_tom = サイン波の高さが落ちるシンセタム（エレクトロ風）
synth-va-library-room_tom = 部屋の響きを足した、少し長く鳴るタム
synth-va-library-trash_crash = 歪ませて帯域を絞った、荒く短めのシンバル
synth-va-library-china_crash = 低い帯域を削って歪ませた、チャイナシンバル風の鋭い響き
synth-va-library-steel_drum = FM のスチールドラム。明るく丸い金属の響き
synth-va-library-marimba = FM のマリンバ。木を叩いたような短い音
synth-va-library-saw_riser = 呼んだところから 4 小節かけてフィルターが開くスーパーソウの上昇。音程のあるライザー
synth-va-library-impact_boom = 歪みと長い残響をつけた 808 の低い「ドーン」。展開の頭に
synth-va-library-oo_voice = 「う」の母音の声のような音。丸く柔らかい
synth-va-library-choir_voice = 「お」の母音で声を重ねた、合唱のような厚い声
synth-va-param-fmode = フィルターの方式(0〜1、既定 0)。0 = 状態変数(ftype で種類を選ぶ。fslope で 12dB / 24dB)、1 = ラダー(24dB/oct のローパス。共振すると太く鳴き、自己発振に近づく。ftype・fslope は無視)
synth-va-param-fdrive = フィルターの前の歪み(0〜100、既定 0)。入力を丸めて倍音を足し、ラダーと組み合わせるとアシッドの太い音になる
synth-va-param-f2 = 2 つ目のフィルター(0〜2、既定 0)。0 = なし、1 = 直列(1 つ目の出力をさらに通す)、2 = 並列(同じ入力を 2 つ通して半分ずつ混ぜる)
synth-va-param-f2_type = 2 つ目のフィルターの種類(0〜3、既定 0。ftype と同じ。0 = ローパス、1 = ハイパス、2 = バンドパス、3 = ノッチ)
synth-va-param-f2_cut = 2 つ目のフィルターのカットオフを 1 つ目からずらす量(0〜127、既定 64 で同じ。cutoff と同じ目盛り)。64 より大きいと高く、小さいと低い
synth-va-param-step_n = ステップ変調のステップ数(1〜16、既定 8)
synth-va-param-step_rate = ステップ 1 つの長さ(16 分音符の数、1〜16、既定 1)。曲のテンポに合う
synth-va-param-step_glide = ステップ間のなめらかさ(0〜100、既定 0)。0 は段差のまま、大きいほど次の値へゆっくり動く
synth-va-param-stp1 = ステップ変調の 1 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-stp2 = ステップ変調の 2 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-stp3 = ステップ変調の 3 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-stp4 = ステップ変調の 4 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-stp5 = ステップ変調の 5 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-stp6 = ステップ変調の 6 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-stp7 = ステップ変調の 7 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-stp8 = ステップ変調の 8 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-stp9 = ステップ変調の 9 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-stp10 = ステップ変調の 10 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-stp11 = ステップ変調の 11 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-stp12 = ステップ変調の 12 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-stp13 = ステップ変調の 13 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-stp14 = ステップ変調の 14 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-stp15 = ステップ変調の 15 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-stp16 = ステップ変調の 16 つ目の値(0〜100、既定 0)。スロットのソース 11 で使う
synth-va-param-mseg_l1 = 多段エンベロープの区間 1 の目標の値(0〜100、既定 100)。スロットのソース 12 で使う
synth-va-param-mseg_t1 = 多段エンベロープの区間 1 の時間(10ms 単位、0〜255、既定 10)。0 ならすぐ目標へ
synth-va-param-mseg_l2 = 多段エンベロープの区間 2 の目標の値(0〜100、既定 60)。スロットのソース 12 で使う
synth-va-param-mseg_t2 = 多段エンベロープの区間 2 の時間(10ms 単位、0〜255、既定 10)。0 ならすぐ目標へ
synth-va-param-mseg_l3 = 多段エンベロープの区間 3 の目標の値(0〜100、既定 60)。スロットのソース 12 で使う
synth-va-param-mseg_t3 = 多段エンベロープの区間 3 の時間(10ms 単位、0〜255、既定 10)。0 ならすぐ目標へ
synth-va-param-mseg_l4 = 多段エンベロープの区間 4 の目標の値(0〜100、既定 0)。スロットのソース 12 で使う
synth-va-param-mseg_t4 = 多段エンベロープの区間 4 の時間(10ms 単位、0〜255、既定 10)。0 ならすぐ目標へ
synth-va-param-mseg_loop = 多段エンベロープのループ(0〜1、既定 0)。1 で最後の区間のあと最初の区間へ戻り、0 なら最後の値を保つ
synth-va-param-hpf_key = ハイパス(hpf)を鳴らした音の高さに追従させる割合(0〜100、既定 0)。hpf の値は C4 を弾いたときの周波数で、100 なら音程に 1:1(1 オクターブ上で 2 倍)。0 は固定。和音は先頭に書いた音の高さに合わせる
synth-va-param-uni_blend = スーパーソウの中央の声と端の声の音量のバランス(0〜100、既定 50)。50 で従来のまま、上げると中央が大きく芯が立ち、下げると中央が小さく広がりだけが残る
synth-va-param-uni_curve = スーパーソウのデチューン配分の曲線(0〜100、既定 50)。50 で従来のまま、上げると中央付近が狭く外側が広い配置になり、下げると均一に近づく。端の最大のずれは detune で決まる
synth-va-param-uni_drift = スーパーソウの声ごとの音程のゆっくりした揺れ(0〜100、既定 0)。100 で ±12 セント。伸ばした音の静止感・硬さを取る
synth-va-param-phase_mode = スーパーソウ・スーパーパルスの発音時の位相(0〜2、既定 0)。0 は固定の位相(毎回同じ)、1 は発音ごとにばらつく(同じ曲は毎回同じ音)、2 は鳴っていない間も回り続けているのと同じ位相(free-run)
synth-va-param-lay_of = 層のトラックの親（親のトラックの番号 + 1、0 は層でない）。`@layer2`・`@layer3` を選ぶと翻訳が書くので、手で書かない
synth-va-param-lay_level = 層の音量(0〜100%、既定 100)
synth-va-param-lay_pan = 層の左右の位置(0〜100、既定 50 が中央)。親のパンの前に掛ける
synth-va-param-lay_semi = 層の音程(0〜96 半音、既定 48 でずれなし)
synth-va-param-lay_cent = 層の音程の微調整(0〜100、既定 50 でずれなし、±50 セント)
synth-va-param-lay_key_lo = 層を鳴らす鍵盤の範囲の下端(0〜127、既定 0)。キースプリット
synth-va-param-lay_key_hi = 層を鳴らす鍵盤の範囲の上端(0〜127、既定 127)
synth-va-param-lay_vel_lo = 層を鳴らす強さ(`v`)の範囲の下端(0〜15、既定 0)。ベロシティで層を切り替える
synth-va-param-lay_vel_hi = 層を鳴らす強さ(`v`)の範囲の上端(0〜15、既定 15)
synth-va-param-lay_fade = 範囲の端で層の音量を下げる幅(0〜100%、既定 0 で切り替え)。上げるほど隣の層となめらかに重なる
synth-va-param-lay_delay = 層の鳴り始めの遅れ(0〜255ms、既定 0)。アタックの層とボディの層をずらす
synth-va-param-poly_voices = ポリフォニック(`%poly=1`)で同時に鳴らせる音の数(8〜32、既定 16)。余韻の長いパッドやペダル、層を重ねた音色で前の音が早く消えるときは 20〜32 に上げ、軽くしたいときは下げる
synth-va-param-poly_restrike = 1 にすると、同じ鍵盤をもう一度打ったとき、まだ鳴っている同じ鍵盤の音を使い回す(既定 0)。物理モデルの弦(@17)では鳴っている弦をもう一度打つのと同じになり、ロールや連打で同時に鳴らせる音の数を使い切らず、先に鳴らした音が途中で止まらない
synth-va-param-macro1 = マクロのつまみ 1(0〜100、既定 0)。`mc1_dst1`〜`mc1_dst3` の行き先を、それぞれの量 `mc1_amt1`〜`mc1_amt3` で動かす。層にも写る
synth-va-param-mc1_dst1 = マクロのつまみ 1 の 1 つ目の行き先(番号は `lfo_dest` と同じ、既定 0)
synth-va-param-mc1_amt1 = マクロのつまみ 1 の 1 つ目の量(0〜200、既定 100 で効かない。100 より下は逆向き)
synth-va-param-mc1_dst2 = マクロのつまみ 1 の 2 つ目の行き先(番号は `lfo_dest` と同じ、既定 0)
synth-va-param-mc1_amt2 = マクロのつまみ 1 の 2 つ目の量(0〜200、既定 100 で効かない。100 より下は逆向き)
synth-va-param-mc1_dst3 = マクロのつまみ 1 の 3 つ目の行き先(番号は `lfo_dest` と同じ、既定 0)
synth-va-param-mc1_amt3 = マクロのつまみ 1 の 3 つ目の量(0〜200、既定 100 で効かない。100 より下は逆向き)
synth-va-param-macro2 = マクロのつまみ 2(0〜100、既定 0)。`mc2_dst1`〜`mc2_dst3` の行き先を、それぞれの量 `mc2_amt1`〜`mc2_amt3` で動かす。層にも写る
synth-va-param-mc2_dst1 = マクロのつまみ 2 の 1 つ目の行き先(番号は `lfo_dest` と同じ、既定 0)
synth-va-param-mc2_amt1 = マクロのつまみ 2 の 1 つ目の量(0〜200、既定 100 で効かない。100 より下は逆向き)
synth-va-param-mc2_dst2 = マクロのつまみ 2 の 2 つ目の行き先(番号は `lfo_dest` と同じ、既定 0)
synth-va-param-mc2_amt2 = マクロのつまみ 2 の 2 つ目の量(0〜200、既定 100 で効かない。100 より下は逆向き)
synth-va-param-mc2_dst3 = マクロのつまみ 2 の 3 つ目の行き先(番号は `lfo_dest` と同じ、既定 0)
synth-va-param-mc2_amt3 = マクロのつまみ 2 の 3 つ目の量(0〜200、既定 100 で効かない。100 より下は逆向き)
synth-va-param-macro3 = マクロのつまみ 3(0〜100、既定 0)。`mc3_dst1`〜`mc3_dst3` の行き先を、それぞれの量 `mc3_amt1`〜`mc3_amt3` で動かす。層にも写る
synth-va-param-mc3_dst1 = マクロのつまみ 3 の 1 つ目の行き先(番号は `lfo_dest` と同じ、既定 0)
synth-va-param-mc3_amt1 = マクロのつまみ 3 の 1 つ目の量(0〜200、既定 100 で効かない。100 より下は逆向き)
synth-va-param-mc3_dst2 = マクロのつまみ 3 の 2 つ目の行き先(番号は `lfo_dest` と同じ、既定 0)
synth-va-param-mc3_amt2 = マクロのつまみ 3 の 2 つ目の量(0〜200、既定 100 で効かない。100 より下は逆向き)
synth-va-param-mc3_dst3 = マクロのつまみ 3 の 3 つ目の行き先(番号は `lfo_dest` と同じ、既定 0)
synth-va-param-mc3_amt3 = マクロのつまみ 3 の 3 つ目の量(0〜200、既定 100 で効かない。100 より下は逆向き)
synth-va-param-step_key = 1 にすると、新しい音ごとにステップ変調を 1 つ目から始め直す(0〜1、既定 0 = 曲に合わせて回り続ける)
synth-va-param-smp_end = サンプラーの終了位置(0〜100%、既定 100 = 最後まで)。100 未満にすると smp_start〜smp_end の区間だけを鳴らす(スライス。繰り返しも区間の中)。終わりは 1ms でなめらかに切る
synth-va-param-wt_slot = %wt=9 で鳴らす取り込んだ表のスロット(0〜7、#wavetable の番号)。空のスロットは鳴らない
synth-va-param-str_decay = 物理モデルの弦(@17)の低域が 60dB 下がる時間(0〜255。0 で 0.1 秒、32 ごとに 2 倍。140 で約 2 秒)。音の高さによらず同じ時間
synth-va-param-str_damp = 物理モデルの弦(@17)の高域(5kHz)の減衰の遅さ(0〜100。100 で低域と同じ速さ、12.5 下げるごとに高域が 2 倍速く消える)。小さいほど丸く、ナイロン弦や古い弦に近い
synth-va-param-str_hard = 物理モデルの弦(@17)を弾く硬さ(0〜100。小さいほど指の腹のように柔らかく、大きいほどピックのように明るい)
synth-va-param-str_pos = 物理モデルの弦(@17)を弾く位置(0〜100。0 で駒のすぐ近く=硬く細い、100 で弦の中央=丸い。その位置で節になる倍音が消える)
synth-va-param-timp_mallet = ティンパニ(@19)の撥の硬さ(0〜100)。柔らかいほど丸く、硬いほど明るく輪郭が立つ
synth-va-param-timp_pos = ティンパニ(@19)の打つ位置(縁からの距離、0〜100%)。真ん中に近いほど低い「ドン」が大きく、音程感が薄れる
synth-va-param-timp_thump = ティンパニ(@19)の打った瞬間の低い「ドン」の量(0〜100)
synth-va-param-timp_damp = ティンパニ(@19)を手で押さえて止める度合い(0〜100)。大きいほど余韻が早く消える
synth-va-param-brass = 金管のブラッシー(0〜100)。強く吹くほど急に高い倍音が増え(波形が急になり、フィルターも開く)、ff の「バリッ」とした鳴りになる。0 で今の音のまま
synth-va-param-brass_curve = ブラッシーの効き方の曲がり(10〜40、0.1 乗単位。25 で 2.5 乗)。大きいほど強く吹き切ったときだけ効く
synth-va-param-brass_lag = 明るさが吹く強さを追う遅れ(0〜100、約 1〜120ms)。音量より少し遅れて明るくなる「パァー」の出だし。強く吹くほど速い
synth-va-param-fall = 離した後の音程(半音、24 = なし)。24 より小さいとフォール(下へ落とす)、大きいとドゥイット(上へしゃくり上げる)
synth-va-param-fall_time = フォール・ドゥイットにかける時間(10ms 単位)
synth-va-param-fall_curve = フォール・ドゥイットの最後ほど速くする度合い(0〜100。0 で直線)
synth-va-param-fall_fade = フォール・ドゥイットで落ちながら音量を絞る量(0〜100)
synth-va-param-bmute = 金管のミュート(0 = なし、1 = ストレート、2 = カップ、3 = ハーモン、4 = プランジャー)
synth-va-param-bmute_open = ミュートの開き(0〜100)。プランジャーとハーモンで共鳴の高さが動く(ワウ)
synth-va-param-bmute_amt = ミュートの効き具合(0〜100)
synth-va-param-flutter = フラッター(舌の震え)の量(0〜100)。速い音量の震え
synth-va-param-flutter_rate = フラッターの速さ(10〜40Hz)
synth-va-param-growl = グロウル(うなり)の量(0〜100)。1 オクターブ下の濁りと不規則な揺れを足す
synth-va-param-ens = アンサンブルの奏者の数(1〜8、1 = なし)。1 つの音符を人数分の音で鳴らし、奏者ごとに出だし・音程・ビブラート・明るさ・位置を少しずつ変える(2 人以上ならポリフォニックで鳴る)
synth-va-param-ens_time = 奏者ごとの出だしのずれの最大(0〜60ms)。音ごとに変わり、1 人目(主席)はそろえる
synth-va-param-ens_pitch = 奏者ごとの音程の癖(0〜30 セント、奏者ごとに固定)
synth-va-param-ens_jitter = 音ごとの音程の揺れ(0〜20 セント)
synth-va-param-ens_vib = ビブラートの奏者ごとの違い(0〜100)。深さの違いと奏者ごとのゆっくりした揺れ
synth-va-param-ens_tone = 明るさの奏者ごとの違い(0〜100)
synth-va-param-ens_spread = 奏者を左右に並べる広がり(0〜100)
synth-va-param-str_exc = 物理モデルの弦(@17)の弾き方(0 ピック=ノイズの塊で明るい、1 指=弾く位置を頂点にした三角の形で丸い、2 ハンマー=短い山で打つ)
synth-va-param-str_vel = 物理モデルの弦(@17)で、強さ(v)が小さいほど柔らかく弾く量(0〜100。0 で強さによらず同じ硬さ)
synth-va-param-str_inh = 物理モデルの弦(@17)の非調和性(0〜100。弦の硬さ。上げるほど高い倍音が少しずつ高くずれ、ピアノ・金属弦・ベースの低音の張りが出る。基音の音程は保つ)
synth-va-param-str_beat = 物理モデルの弦(@17)の 2 つ目の振動面のずれ(0〜100、20 ごとに 1 セント)。0 で 1 つだけ。上げると減衰が二段になり、ゆっくりうなる
synth-va-param-str_key = 物理モデルの弦(@17)の音域による減衰の変わり方(0〜100。0 で音の高さによらず同じ時間、50 で C4 から 1 オクターブ上がるごとに半分)
synth-va-param-body_type = 胴の共鳴(body)の種類(0 ヴァイオリン系、1 アコースティックギター、2 響板=ピアノ・ハープ)
synth-va-param-glide = つないだ音(&)で高さが変わるときに、前の高さから滑らせる時間(ミリ秒)。0 = 段差のまま。弦楽器・歌の音の移り目に(30〜80 くらい)
synth-va-param-glide_dip = つないだ音(&)で高さが変わるときに、弓を一瞬緩める深さ(dB)。0 = なし。音量と明るさが 70ms ほど下がって戻り、移り目がなじむ(4〜6 くらい)
synth-va-param-bow_pos = 弓で弦を擦る位置(弦の長さの %、0 = なし)。その位置の整数倍の倍音が弱くなり、倍音の並びがでこぼこになる。ヴァイオリンは 8〜13
synth-va-param-bow_drift = 弓の圧のゆっくりした揺らぎ(0〜100)。音量・明るさ・音程が数 Hz で不規則に少しだけ揺れる(100 で約 ±1.6dB・±8 セント)。ノイズは足さない
synth-va-param-vbody = 弓で弾く弦楽器の細かい胴の共鳴(0〜100)。32 個の鋭い共鳴と、2〜3.5kHz の山・高域の落ち込みで、倍音の並びを本物のヴァイオリンに近づける。大きさは body_shift で変える
synth-va-param-symp = 共鳴弦の響き(0〜100)。弾いていない開放弦が、合う倍音で鳴り出して重なる(調弦は body_shift で決まる：ヴァイオリン・ヴィオラ・チェロ・コントラバス)
synth-va-param-tube_mode = ノイズで鳴らす管(@18)の作り(1 管とジェット=フルート・尺八向け、0 共鳴の束=砂や風のような共鳴音向け)。それぞれの作りは自分のパラメータだけを読む
synth-va-param-tube_breath = 管とジェット(@18 の tube_mode 1)の息の音の量(0〜100。吹く圧を揺らし、歌口から漏れる息の音を足す)
synth-va-param-tube_q = 共鳴の束(@18 の tube_mode 0)の共鳴の鋭さ(0〜100。高いほど音程の近くに集まり、低いほど息っぽい)
synth-va-param-tube_odd = 共鳴の束(@18 の tube_mode 0)で、奇数の倍音だけにする(1 = 閉じた管の中空の音)
synth-va-param-tube_jet = 管とジェット(@18 の tube_mode 1)のジェットの長さの割合(0〜100。大きくすると高い音域へ跳ぶことがある)
synth-va-param-tube_blow = 管とジェット(@18 の tube_mode 1)の吹く強さ(0〜100。弱いと息の音が多く、強いとはっきり鳴る)
synth-va-param-tube_air = 共鳴の束(@18 の tube_mode 0)で、共鳴を通らない空気の音の量(0〜100)
synth-va-param-tube_dark = 管とジェット(@18 の tube_mode 1)の管の出口の反射の暗さ(0〜100。大きいほど丸く柔らかい)
synth-va-param-reed_mode = リード(@26)の作り(0 = 管とリード:バグパイプ・ショーム、1 = 自由リード:アコーディオン・コンサーティーナ)
synth-va-param-reed_bore = 管とリード(@26 の reed_mode 0)の管の形(0 = 円錐:すべての倍音、1 = 円筒:奇数の倍音が強い)
synth-va-param-reed_press = リード(@26)の吹く圧(0〜100。大きいほど大きく鋭い音)
synth-va-param-reed_stiff = リード(@26)の硬さ(0〜100。大きいほど閉じている時間が長く、ざらついた音)
synth-va-param-reed_breath = リード(@26)の流れの乱れの音(0〜100)
synth-va-param-reed_wobble = リード(@26)の圧と高さのゆっくりした揺らぎと、音ごとの吹く圧のばらつき(0〜100。袋・ふいご・吹く人の息)
synth-va-param-reed_dark = リード(@26)の管の損失や、自由リードの部屋の共鳴の暗さ(0〜100。大きいほど丸い)
synth-va-param-vel_tone = 音符の強さ(v)で音の明るさを変える量(0〜100、既定 0)。どの音の作り方でも同じ意味で、v が 15 より小さいほど柔らかくなる(FM は変調の深さ、加算合成は倍音の傾き、弦は弾く硬さとフィルター、そのほかはフィルター)。v15 の音は変えない
synth-va-param-vel_amp = 音符の強さ(v)で音量を変える幅(%、0〜200、既定 100)。100 で v の 1 段が 1.5dB、50 で半分、200 で倍、0 で強弱を付けても音量が変わらない。v12 の音量は変えない
synth-va-param-tone_bright = 音色全体の明るさ(0〜200、既定 100)。大きいほど明るく、小さいほど丸い。音の作り方(フィルター・FM・加算合成・弦など)によらず、どの音色でも同じ向きに効く
synth-va-param-tone_len = 鳴らした音が消えるまでの長さ(%、10〜400、既定 100)。50 で半分、200 で 2 倍。減衰と余韻の時間に掛け、音の作り方によらず、どの音色でも同じ意味で効く
synth-va-param-acurve = 音量のエンベロープの立ち上がりの曲がり具合(0〜100、既定 50 = 直線)。小さいほど上に凸(すぐ立ち、最後にゆっくり着く。アナログ風)、大きいほど下に凸(ゆっくり始まり、最後に急に立つ)。attack の長さは変わらない
synth-va-param-dcurve = 音量のエンベロープの減衰の曲がり具合(0〜100、既定 50 = 今までの指数の形)。0 で直線、大きいほど最初に急に落ちて長く尾を引く。decay の長さは変わらない
synth-va-param-rcurve = 音量のエンベロープの余韻の曲がり具合(0〜100、既定 50 = 今までの指数の形)。0 で直線、大きいほど最初に急に落ちて長く尾を引く。release の長さは変わらない
synth-va-param-facurve = フィルターのエンベロープの立ち上がりの曲がり具合(acurve と同じ見方、既定 50)
synth-va-param-fdcurve = フィルターのエンベロープの減衰の曲がり具合(dcurve と同じ見方、既定 50)
synth-va-param-frcurve = フィルターのエンベロープの余韻の曲がり具合(rcurve と同じ見方、既定 50。frelease が 0 のときは使わない)
synth-va-param-menv1_acurve = 汎用のエンベロープ 1 の立ち上がりの曲がり具合(acurve と同じ見方、既定 50)
synth-va-param-menv1_dcurve = 汎用のエンベロープ 1 の減衰の曲がり具合(dcurve と同じ見方、既定 50)
synth-va-param-menv1_rcurve = 汎用のエンベロープ 1 の余韻の曲がり具合(rcurve と同じ見方、既定 50)
synth-va-param-menv2_acurve = 汎用のエンベロープ 2 の立ち上がりの曲がり具合(acurve と同じ見方、既定 50)
synth-va-param-menv2_dcurve = 汎用のエンベロープ 2 の減衰の曲がり具合(dcurve と同じ見方、既定 50)
synth-va-param-menv2_rcurve = 汎用のエンベロープ 2 の余韻の曲がり具合(rcurve と同じ見方、既定 50)
synth-va-param-lfo_phase = LFO の始める位置(1 周を 100 とした割合)。lfo_key 1 なら音の頭から、0 なら曲の頭からずらす
synth-va-param-lfo2_phase = LFO2 の始める位置(1 周を 100 とした割合)
synth-va-param-lfo_once = 1 = LFO を 1 回だけ動かす(1 周して止まり、終わりの値を保つ。エンベロープのように使う)
synth-va-param-lfo2_once = 1 = LFO2 を 1 回だけ動かす
synth-va-param-fdrive_os = フィルターの前の歪み(fdrive)を 2 倍のレートで計算する(1)。折り返しを減らす。遅れが約 15 サンプル増える
synth-va-param-choke = ドラムのチョークの番号(0 = 使わない)。同じ番号のトラックのドラムは、どれかが叩かれるとほかの鳴っているものが約 10ms で止まる(オープンハットをクローズで止める)
synth-va-tonefile-wind-1 = va の音色集：笛・リード（#include "@va/wind"）。アイリッシュ・ケルトの笛・パイプ・蛇腹の楽器。装飾音（`(e)d4`・`d4:cut`・`d4.:roll`）と合わせて使う
synth-va-tonefile-celtic-1 = va の音色集のうち、アイリッシュ・ケルト・ファンタジー向けの楽器が入った種類をまとめて読む（#include "@va/celtic"）
synth-va-library-tin_whistle = ノイズで鳴らす管（@18）のティンホイッスル。明るく息の混ざった高い笛で、ビブラートは控えめ。o5〜o6 の速い旋律とカット・ロールに向く
synth-va-library-low_whistle = ノイズで鳴らす管（@18）のローホイッスル。息の多い暗い音で、ビブラートが深め。o4〜o5 のゆっくりした旋律（エア）向け
synth-va-library-recorder = ノイズで鳴らす管（@18）のリコーダー。息の音が少なく素直で、ビブラートなし。古楽・中世風の旋律向け
synth-va-library-uilleann_pipes = イリアンパイプス風のチャンター（鋸歯状波＋「お」寄りのフォルマント）。柔らかく甘いリードの音。ドローンは pipe_drone を別のトラックで重ねる
synth-va-library-bagpipe = ハイランド・バグパイプ風のチャンター（鋸歯状波＋「い」寄りのフォルマント＋歪み）。強弱のない明るく鋭いリードの音。ドローンは pipe_drone を別のトラックで重ねる
synth-va-library-pipe_drone = パイプのドローン（持続低音）。暗い鋸歯状波をゆっくり立ち上げて左右に広げる。別のトラックで主音と 5 度（`'d >d'1` など）を伸ばし続けて使う
synth-va-library-accordion = アコーディオン（ミュゼット）。矩形波 2 枚を約 15 セントずらして重ね、ふいごの揺れを少し足した。和音も弾ける
synth-va-library-concertina = コンサーティーナ。アコーディオンより明るく軽い蛇腹の音で、ずらしは小さい。ジグ・リールの旋律向け
synth-va-library-irish_fiddle = アイリッシュ・フィドル。ヴァイオリンより明るく、弓のざらつきを足し、ビブラートはほとんどかけない。速いリールとロール向け
synth-va-library-hurdy_gurdy = ハーディ・ガーディ風。車輪でこすり続ける鼻にかかった弦の音で、ビブラートなし。ドローンは pipe_drone などを別のトラックで重ねる
synth-va-library-celtic_harp = 物理モデルの弦（@17）の金属弦のケルティックハープ。指で弾いた明るい音が長く響き、共鳴弦の響きが重なる
synth-va-library-bouzouki = 物理モデルの弦（@17）のアイリッシュ・ブズーキ。ピックで弾く複弦（2 本を少しずらした層）の金属的な音。伴奏の刻み向け
synth-va-library-mandolin = 物理モデルの弦（@17）のマンドリン。高く短い複弦のピックの音。トレモロはロール `c4:32` で弾く
synth-va-library-lute = 物理モデルの弦（@17）のリュート。ガット弦を指で弾いた丸く柔らかい複弦の音。古楽・中世風の伴奏向け
synth-va-library-bodhran = ティンパニ（@19）で作ったバウロン（枠太鼓）。硬いばちで打つ乾いた低い膜の音。高さで張りを変えられる（o2 前後）

# 楽器ごとの音色（tones/va/instruments.txt の表に並ぶ音色）。キーは synth-va-library-<名前>
synth-va-library-sync_lead = ハードシンクで叫ぶリード
synth-va-library-ladder_lead = 太く滑らかな単音のアナログリード。プログレに
synth-va-library-sine_lead = 滑るサイン波のリード。G ファンクに
synth-va-library-theremin = 音の間を滑り続けるテルミン。幽霊や宇宙人に
synth-va-library-pwm_lead = パルス幅が揺れる厚いアナログリード
synth-va-library-acid_lead = 歪んで鳴くアシッドリード
synth-va-library-hoover_lead = レイヴのフーバーリード
synth-va-library-festival_lead = フェス向けの大きなスーパーソウのリード
synth-va-library-soft_super_lead = 角の丸いスーパーソウのリード。切ない旋律に
synth-va-library-future_lead = しゃくり上げて揺れるフューチャーベースのリード
synth-va-library-pulse_12_lead = 12.5% の細い矩形波。8 ビット機の主旋律に
synth-va-library-pulse_50_lead = 50% の矩形波に短いエコーを足したチップのリード
synth-va-library-crush_lead = 粗くざらつくビットクラッシュのリード
synth-va-library-arcade_fm_lead = アーケード風の明るい FM リード
synth-va-library-soft_fm_lead = 木管のように柔らかい FM リード
synth-va-library-dist_lead = 強く歪ませた攻撃的なリード。戦闘曲に
synth-va-library-formant_lead = 母音が動くウェーブテーブルのリード
synth-va-library-digital_lead = 硬く冷たいデジタル波形のリード
synth-va-library-soft_hoover_lead = 角を丸めたフーバーリード。切ない旋律のレイヴに
synth-va-library-nylon_guitar = 指で弾くナイロン弦のギター。ボサノヴァや静かな村に
synth-va-library-steel_guitar = ピックで弾く鉄弦のアコースティックギター
synth-va-library-strum_guitar = かき鳴らしの伴奏に向く、低音を抑えたアコースティックギター
synth-va-library-twelve_string = オクターブ上の弦を重ねた 12 弦ギター
synth-va-library-jazz_guitar = 箱ものの丸いジャズギター
synth-va-library-chime_guitar = コーラスのかかったきらびやかなクリーンギター
synth-va-library-funk_guitar = 短く歯切れのよいカッティングのギター
synth-va-library-tremolo_guitar = 音量が揺れ、ばね風の残響がつく荒野のギター
synth-va-library-crunch_guitar = 軽く歪ませたロックの伴奏ギター
synth-va-library-metal_guitar = 中域を削った重いメタルギター。5 度の和音で使う
synth-va-library-lead_guitar = 伸ばすとフィードバックが育つソロ用の歪んだギター
synth-va-library-fuzz_guitar = 潰れたファズのギター。サイケやガレージに
synth-va-library-wah_guitar = 拍に合わせてワウが開閉するギター
synth-va-library-concert_harp = ホールで響くオーケストラのハープ。グリッサンドに
synth-va-library-mute_harp = 根元を弾いて手で止める短いハープ
synth-va-library-sitar = 駒でびりびり鳴り、共鳴弦が残るシタール
synth-va-library-soft_sitar = うなりを抑えた、瞑想的なシタール
synth-va-library-banjo = 皮の胴で短く明るく鳴るバンジョー
synth-va-library-ukulele = 小さな胴のウクレレ。のどかな島や日常に
synth-va-library-shamisen = 撥が皮に当たる三味線。祭りや時代物に
synth-va-library-soft_koto = 指の腹で弾く柔らかい琴
synth-va-library-guzheng = 金属弦の古箏。中国風の華やかな旋律に
synth-va-library-pipa = 爪で強く弾く琵琶（ピパ）。張りつめた速い動きに
synth-va-library-oud = 深い胴のウード。砂漠や市場に
synth-va-library-santur = 細い撥で弦を打つサントゥール。きらきらと重なる
synth-va-library-section_pizzicato = 弦の合奏のピチカート。忍び足やコミカルな場面に
synth-va-library-snap_pizzicato = 弦が指板に当たって鳴る強いピチカート
synth-va-library-soft_pluck = サイン波を中心にした丸いプラック。静かなアルペジオに
synth-va-library-super_pluck = スーパーソウの明るいプラック。EDM の和音の刻みに
synth-va-library-acid_pluck = 共振のきついアシッドなプラック
synth-va-library-fm_pluck = FM の硬く木質なプラック
synth-va-library-glass_pluck = ガラスのような薄いウェーブテーブルのプラック
synth-va-library-chip_pluck = 細い矩形波のチップ風プラック。速いアルペジオに
synth-va-library-comb_pluck = 鋭く弾いた弦の共鳴だけで鳴らす、きらっとした電子プラック
synth-va-library-soft_bouzouki = 指で弾く柔らかいブズーキ。静かな伴奏に
synth-va-library-tremolo_mandolin = 細かく弾き続けるトレモロのマンドリン。水辺の町や恋の場面に
synth-va-library-bright_lute = 爪で弾く輪郭のはっきりしたリュート。酒場や吟遊詩人に
synth-va-library-soft_banjo = 爪をつけずに弾く古風で丸いバンジョー
synth-va-library-strum_ukulele = かき鳴らしに向く明るいウクレレ
synth-va-library-soft_shamisen = 細い棹の、艶のある静かな三味線。座敷や雨の場面に
synth-va-library-soft_pipa = 爪を当てずに弾く静かな琵琶（ピパ）。月夜の場面に
synth-va-library-bright_oud = 撥を強く当てる明るいウード。踊りの旋律に
synth-va-library-soft_santur = 布を巻いた撥の柔らかいサントゥール
synth-va-library-warm_pad = 暖かいアナログのパッド。どんな曲にもなじむ
synth-va-library-sweep_pad = フィルターがゆっくり開閉するパッド
synth-va-library-phase_pad = フェイザーでうねる 70 年代の宇宙的なパッド
synth-va-library-sine_pad = サイン波だけの静かなパッド。瞑想や水中に
synth-va-library-dark_pad = 低くこもった不穏なパッド。洞窟や地下牢に
synth-va-library-horror_pad = 濁った倍音がゆらぐ不協和なパッド。恐怖の場面に
synth-va-library-drone_pad = 共鳴しながら動き続ける重いドローン
synth-va-library-choir_pad = 声のような母音が動くパッド
synth-va-library-ooh_pad = 「うー」と響く丸い声のパッド
synth-va-library-string_pad = 弦の合奏のように使えるシンセパッド
synth-va-library-octave_string_pad = 1 オクターブ上を重ねた明るいストリングマシン風のパッド
synth-va-library-glass_pad = ガラスのように澄んだパッド。氷や水晶の場面に
synth-va-library-fm_pad = 80 年代のデジタルシンセの柔らかい FM パッド
synth-va-library-lofi_pad = テープで揺れるローファイのパッド
synth-va-library-space_pad = 広い宇宙を漂うパッド
synth-va-library-shimmer_pad = 残響が上へ昇り続ける天上のパッド
synth-va-library-pulse_pad = 8 分音符で脈打つパッド
synth-va-library-step_pad = フィルターが刻みで動くリズミカルなパッド
synth-va-library-house_stab = ディープハウスの短い和音
synth-va-library-rave_stab = 荒いレイヴの和音の一撃
synth-va-library-dub_stab = エコーの中に消えていくダブテクノの和音
synth-va-library-orchestra_hit = 全員で鳴らすオーケストラヒット
synth-va-library-lofi_orchestra_hit = 80 年代のサンプラー風の粗いオーケストラヒット
synth-va-library-piano_stab = 短く切ったハウスのピアノの和音
synth-va-library-organ_stab = ガラージ・ハウスのオルガンの和音
synth-va-library-super_chord = 壁のように厚いスーパーソウの和音
synth-va-library-soft_chord = 角の丸いスーパーソウの和音。チルな曲に
synth-va-library-chip_chord = 矩形波のチップ風の和音
synth-va-library-soft_chip_chord = 角の丸いチップ風の和音。街や宿屋の曲に
synth-va-library-glockenspiel = 硬い撥で打つ鉄琴（グロッケン）。旋律の縁取りに
synth-va-library-soft_glockenspiel = 柔らかい撥の鉄琴。子守唄や雪の場面に
synth-va-library-celesta = 共鳴箱つきの鍵盤の鉄琴（チェレスタ）。魔法や夜の場面に
synth-va-library-bright_celesta = 高い倍音を強めた、きらきらしたチェレスタ
synth-va-library-vibraphone = 羽根が回って音量が揺れるビブラフォン。ジャズやラウンジに
synth-va-library-dry_vibraphone = 羽根を止め、ペダルを上げた短いビブラフォン
synth-va-library-bowed_vibraphone = 弓で擦ったように長く伸びるビブラフォン。静かな緊張に
synth-va-library-tubular_bells = 金属の管を吊るした鐘（チューブラーベル）。儀式や時の経過に
synth-va-library-church_bell = 短 3 度の唸りを持つ大きな教会の鐘
synth-va-library-hand_bell = 合奏で使う手持ちのハンドベル。冬や教会の場面に
synth-va-library-gamelan = 2 枚の板のずれが唸るガムランの青銅の響き。南国の寺院に
synth-va-library-wind_chime = 風鈴のように散る高い金属音。ディレイで重なっていく
synth-va-library-crystal_bell = 残響が 1 オクターブ上へ昇る水晶のベル
synth-va-library-chip_bell = 矩形波のチップ風ベル。アイテム取得や街の曲に
synth-va-library-analog_bell = リングモジュレーションで作るアナログ風の濁ったベル
synth-va-library-kalimba = 親指ではじくカリンバ。丸く短い余韻で、森や村の場面に
synth-va-library-buzz_kalimba = 金具がびりびり鳴る、アフリカ風のカリンバ
synth-va-library-old_music_box = 古びてゆがんだオルゴール。廃屋や思い出の場面に
synth-va-library-bright_piano = 明るく輪郭の立つグランドピアノ。ポップスやロックの伴奏で前に出る
synth-va-library-felt_piano = フェルトを挟んだ柔らかいピアノ。鍵盤の動く音が近くに聞こえる
synth-va-library-upright_piano = 箱鳴りのするアップライトピアノ。わずかに調律が揺れ、響きが短い
synth-va-library-honkytonk_piano = 酒場の調律のずれたピアノ（ホンキートンク）。ラグタイムやコミカルな場面に
synth-va-library-lofi_piano = 古いテープに録ったようなローファイのピアノ。高域が丸く、音程がゆっくり揺れる
synth-va-library-cinematic_piano = 大きなホールで長く響く、劇伴向けの暗めのピアノ
synth-va-library-electric_grand = 弦をピックアップで拾うエレクトリックグランド。80 年代のバラードに
synth-va-library-house_piano = ハウスの和音の刻みに向く、硬く圧縮したデジタルピアノ
synth-va-library-tine_epiano = 金属棒を打つ電気ピアノ。左右に揺れるトレモロつき
synth-va-library-bark_epiano = 強く弾くと歪む電気ピアノ。ファンクやソウルのバッキングに
synth-va-library-reed_epiano = 金属の薄い板を鳴らす電気ピアノ。鼻にかかった音と音量のトレモロ
synth-va-library-glass_epiano = ガラスのように澄んだ、80 年代のデジタル電気ピアノ
synth-va-library-phase_epiano = フェイザーでゆっくりうねる電気ピアノ。ネオソウルやアンビエントに
synth-va-library-lofi_epiano = こもってざらついたローファイの電気ピアノ。lofi hip hop に
synth-va-library-jazz_organ = ドローバー 3 本と打鍵のパーカッションのジャズオルガン。回転スピーカーは遅い
synth-va-library-rock_organ = アンプで歪ませ、回転スピーカーを速く回したロックオルガン
synth-va-library-gospel_organ = 低い段と一番高い段を開いた、きらめくゴスペルオルガン
synth-va-library-click_organ = 打鍵のパーカッションを強めた歯切れのよいオルガン。ハウスのリフにも
synth-va-library-combo_organ = 60 年代の小型の電子オルガン。薄く明るい音に速いビブラート
synth-va-library-pipe_organ = 大聖堂に響くパイプオルガンの合奏。壮大な場面やラスボスに
synth-va-library-flute_organ = 笛の管だけの静かなパイプオルガン。祈りや回想の場面に
synth-va-library-reed_organ = 足踏みの空気で鳴らす素朴なリードオルガン（ハーモニウム）
synth-va-library-funk_clav = 弦を打つ電気クラビネット。ファンクの細かい刻みに
synth-va-library-wah_clav = ワウを踏んだクラビネット。拍に合わせて「ワカワカ」と動く
synth-va-library-mute_clav = ミュートを効かせた短いクラビネット。パーカッションのように刻む
synth-va-library-harpsichord = 弦を爪ではじくチェンバロ。バロックや古城の場面に
synth-va-library-grand_harpsichord = オクターブ上の弦を重ねた、華やかなチェンバロ
synth-va-library-lute_harpsichord = 弦に布を当てた柔らかいチェンバロ（リュートストップ）
synth-va-library-toy_piano = 小さな金属の棒を打つおもちゃのピアノ
synth-va-library-music_keys = 矩形波の素直なポリシンセの鍵盤。和音の伴奏に
synth-va-library-bell_keys = 鐘の余韻を重ねたデジタルな鍵盤。幻想的な場面に
synth-va-library-soft_dulcimer = 革を巻いた撥の柔らかいハンマーダルシマー
synth-va-library-bright_toy_piano = 金属の倍音が目立つ、不気味なおもちゃのピアノ
synth-va-library-eh_voice = 「えー」と歌う独唱。旋律の代わりに
synth-va-library-soprano_voice = オペラ風のソプラノ。聖堂や悲劇に
synth-va-library-hum_voice = 口を閉じたハミング。子守唄や思い出に
synth-va-library-ooh_choir = 「うー」と歌う柔らかい合唱
synth-va-library-aah_choir = 「あー」と歌う大きな混声合唱
synth-va-library-dark_choir = 低い男声の重い合唱。魔王や儀式に
synth-va-library-boys_choir = ビブラートの少ない澄んだ少年合唱
synth-va-library-stab_choir = 「アッ」と短く叫ぶ合唱の一撃
synth-va-library-talk_synth = 拍ごとに母音が動く、しゃべるシンセ
synth-va-library-airy_voice = 息と残響に溶ける、妖精のような声
synth-va-library-contrabass = 弓で弾くコントラバス。低い旋律や重い支えに
synth-va-library-mute_violin = 弱音器をつけたヴァイオリン。ささやくように暗く柔らかい
synth-va-library-solo_violin_expr = ビブラートの深い、歌うような独奏ヴァイオリン
synth-va-library-tremolo_violin = 弓を細かく往復させるトレモロのヴァイオリン。不安や緊迫に
synth-va-library-spiccato_violin = 弓を弾ませて短く切るヴァイオリン
synth-va-library-solo_cello_expr = 深いビブラートで歌う独奏チェロ
synth-va-library-pluck_cello = 指ではじくチェロ。ジャズ風の低い動きに
synth-va-library-mute_viola = 弱音器をつけたヴィオラ。内声を暗く支える
synth-va-library-legato_strings = 音のつながりを重視した弦の合奏。旋律にも和音にも
synth-va-library-spiccato_strings = 短く刻む弦の合奏。疾走や戦闘のリズムに
synth-va-library-tremolo_strings = トレモロの弦の合奏。敵の気配や決戦の前に
synth-va-library-mute_strings = 弱音器をつけた弦の合奏。静かで暖かい背景に
synth-va-library-low_strings = チェロとコントラバスを重ねた重い低弦
synth-va-library-marcato_strings = 音の頭を強く押し出す弦の合奏。勇ましい主題に
synth-va-library-chamber_strings = 4 人ほどの小さな弦の合奏。近くて親密な響き
synth-va-library-tape_strings = テープで再生する鍵盤の弦。70 年代のプログレ風
synth-va-library-machine_strings = コーラスで厚くした 70 年代のストリングマシン
synth-va-library-soft_hurdy_gurdy = 車輪を軽く回す、暗く柔らかいハーディ・ガーディ
synth-va-library-spiccato_contrabass = 弓を弾ませて短く切るコントラバス。戦闘の低い刻みに
synth-va-library-bright_trumpet = 高らかに突き抜ける独奏トランペット。ファンファーレに
synth-va-library-flugelhorn = 丸く柔らかいフリューゲルホルン。夕景やバラードに
synth-va-library-cup_trumpet = カップミュートの、遠くで鳴るような柔らかいトランペット
synth-va-library-straight_trumpet = ストレートミュートの細く鋭いトランペット
synth-va-library-hard_horn = 割れるほど強く吹くホルン。英雄や狩りの主題に
synth-va-library-mute_horn = ミュートをつけた遠いホルン。霧や不安の場面に
synth-va-library-bass_trombone = 低音を支える太いバストロンボーン
synth-va-library-soft_trombone = 静かに歌う柔らかいトロンボーン
synth-va-library-hard_tuba = 歯切れよく刻むチューバ。行進曲や大柄な敵に
synth-va-library-power_brass = 低音まで重ねた壮大な金管の合奏。決戦や予告編に
synth-va-library-soft_brass_ens = 柔らかく重なる金管の和音。荘厳な背景に
synth-va-library-stab_brass = 短く鋭い金管の一撃。ファンクやビッグバンドに
synth-va-library-swell_brass = じわじわ膨らむ金管。場面転換の盛り上げに
synth-va-library-synth_brass = 80 年代のアナログポリシンセのブラス
synth-va-library-warm_synth_brass = ゆっくり開く暖かいシンセブラス。SF の夜景に
synth-va-library-super_brass = スーパーソウを重ねた派手なシンセブラス
synth-va-library-fm_brass = 硬く金属的な FM のブラス。16 ビット機風の曲に
synth-va-library-bright_flugelhorn = 少し張って吹くフリューゲルホルン。ジャズの旋律に
synth-va-library-concert_flute = オーケストラのフルート。息は控えめで輪郭がはっきりする
synth-va-library-breathy_flute = 息の音を多く含む、ささやくフルート
synth-va-library-piccolo = 高く鋭いピッコロ。o6 前後で使う
synth-va-library-flutter_flute = 舌を震わせるフラッターのフルート。不気味な森に
synth-va-library-pan_flute = 管ごとに息が当たるパンフルート。高原や遺跡に
synth-va-library-shakuhachi = しゃくり上げて深く揺れる尺八。侍や霧の山に
synth-va-library-shinobue = 祭囃子の高く澄んだ篠笛
synth-va-library-bansuri = 音の間を滑らかにつなぐ、竹のバーンスリー
synth-va-library-ocarina = 土のオカリナ。素朴で丸く、冒険の旋律に
synth-va-library-whistling = 口笛。荒野の決闘や気ままな旅に
synth-va-library-soprano_recorder = 学校で吹くような明るいソプラノリコーダー
synth-va-library-clarinet = 奇数倍音の中空な響きのクラリネット
synth-va-library-soft_clarinet = 弱く吹いた暗く丸いクラリネット
synth-va-library-bass_clarinet = 低くうごめくバスクラリネット。o3 前後で使う
synth-va-library-oboe = 細く哀愁のあるオーボエ
synth-va-library-english_horn = オーボエより低く暗いイングリッシュホルン。望郷の場面に
synth-va-library-bassoon = おどけても哀しくも聞こえるバスーン。o3 前後で使う
synth-va-library-soprano_sax = 滑らかに歌うソプラノサックス。夜の街や AOR に
synth-va-library-alto_sax = 芯のあるアルトサックス。ジャズやファンクの旋律に
synth-va-library-tenor_sax = 息の混じる太いテナーサックス。o4 前後で使う
synth-va-library-growl_sax = うなりながら吹く荒いサックス。ロックンロールに
synth-va-library-baritone_sax = 低く吠えるバリトンサックス。o2〜o3 のリフに
synth-va-library-harmonica = 手のひらで音を揺らすハーモニカ。旅や夕暮れに
synth-va-library-blues_harp = アンプで歪ませ、音をベンドするブルースハープ
synth-va-library-melodica = 鍵盤ハーモニカ。のんきな町やダブに
synth-va-library-shawm = けたたましい木のリード笛（ショーム・チャルメラ）。市場や異国の軍隊に
synth-va-library-duduk = 嘆くように滑るドゥドゥク。砂漠や喪失の場面に
synth-va-library-woodwind_ens = 木管の合奏。牧歌的な和音の背景に
synth-va-library-breathy_pan_flute = 息を多く含む、遠くまで響くパンフルート
synth-va-library-soft_shakuhachi = 息を抑えた、静かに瞑想する尺八
synth-va-library-soft_shinobue = 息まじりの柔らかい篠笛。夏の夜の旋律に
synth-va-library-bright_bansuri = 息を絞った明るいバーンスリー。軽やかな旋律に
synth-va-library-bass_ocarina = 息の混じる大きな低いオカリナ。洞窟や遺跡に。o3〜o4 で使う
synth-va-library-soft_whistling = 息の混じる、遠くから聞こえる口笛
synth-va-library-staccato_bassoon = 短く切っておどけるファゴット。忍び足やいたずらに
synth-va-library-dub_melodica = テープの残響に沈むダブの鍵盤ハーモニカ
synth-va-library-soft_shawm = おとなしい室内用のリード笛。中世の宮廷に
synth-va-library-bright_duduk = 張りのある、訴えかけるドゥドゥク
synth-va-library-staccato_woodwinds = 短く刻む木管の合奏。小動物や街の朝に
synth-va-library-round_finger_bass = 丸く太い指弾きのベース。バラードやソウルに
synth-va-library-pick_bass = ピックで弾く硬いベース。ロックに
synth-va-library-slap_bass = 親指で叩くスラップベース。ファンクやフュージョンに
synth-va-library-mute_bass = 手でミュートした短いベース。モータウン風の動きに
synth-va-library-fretless_bass = 滑らかに滑るフレットレスベース
synth-va-library-upright_bass = 指ではじくウッドベース。ジャズに
synth-va-library-mute_upright_bass = 短く弾むウッドベース。スウィングやロカビリーに
synth-va-library-acid_bass = 共振がうねるアシッドベース
synth-va-library-ladder_bass = 太いラダーフィルターのアナログベース
synth-va-library-fm_bass = 硬く弾む FM ベース。80 年代や 16 ビット機風の曲に
synth-va-library-solid_fm_bass = 打点のはっきりした多オペレーターの FM ベース
synth-va-library-organ_bass = 90 年代ハウスのオルガンベース
synth-va-library-hoover_bass = うなるレイヴのフーバーベース
synth-va-library-growl_bass = 拍に合わせてうなるダブステップのベース
synth-va-library-neuro_bass = ノッチが動き回るドラムンベースのニューロベース
synth-va-library-fold_bass = 波形を折り返して倍音を出す、金属的なベース
synth-va-library-slide_808 = つないだ音で滑る 808 のベース。トラップに
synth-va-library-dist_808 = 歪ませて小さなスピーカーでも聞こえる 808 ベース
synth-va-library-triangle_bass = 三角波の8 ビット機風ベース
synth-va-library-pulse_chip_bass = 矩形波のチップ風ベース
synth-va-library-dub_bass = 丸く沈むダブ・レゲエのベース
synth-va-library-offbeat_bass = 裏拍で弾むトランスのベース
synth-va-library-psy_bass = 短く締まったサイケデリックトランスのベース
synth-va-library-rock_kick = 踏む音のはっきりした生のキック。ロックに
synth-va-library-jazz_kick = 小さく丸い、響きのあるキック。ジャズに
synth-va-library-orchestral_bass_drum = オーケストラの大太鼓。遠雷のように響く
synth-va-library-house_kick = 四つ打ちに向く締まったハウスのキック
synth-va-library-techno_kick = 低く唸る残響つきのテクノのキック
synth-va-library-trance_kick = 頭のクリックが鋭いトランスのキック
synth-va-library-hardstyle_kick = 音程が落ちながら激しく歪むハードスタイルのキック
synth-va-library-trap_kick = 長い低音に短い打点を足したトラップのキック
synth-va-library-lofi_kick = こもってざらつくローファイのキック
synth-va-library-chip_kick = 音程を急に落とすチップ風のキック
synth-va-library-rock_snare = 胴の太いロックのスネア
synth-va-library-tight_snare = 短く乾いたスネア。ファンクに
synth-va-library-brush_snare = ブラシで擦るスネア。ジャズやバラードに
synth-va-library-military_snare = 響き線の鳴る行進曲のスネア
synth-va-library-gate_snare = 残響をぶつっと切る 80 年代のゲートスネア
synth-va-library-snare_808 = 胴の音程が残る 808 風の軽いスネア
synth-va-library-snare_909 = ノイズの張った 909 風のスネア
synth-va-library-trap_snare = 高く抜けるトラップのスネア
synth-va-library-edm_snare = 広い残響を足した EDM のスネア
synth-va-library-lofi_snare = 粗くこもったローファイのスネア
synth-va-library-chip_snare = 粗いノイズだけのチップ風スネア
synth-va-library-tight_clap = 短く乾いたクラップ
synth-va-library-big_clap = 広い残響の大きなクラップ
synth-va-library-finger_snap = 指を鳴らす音。R&B やジャズに
synth-va-library-low_cowbell = 少し長く鳴るこもったカウベル
synth-va-library-tight_hat = ごく短く高いハイハット。細かい刻みに
synth-va-library-rock_hat = 少し開いた太いハイハット。ロックに
synth-va-library-lofi_hat = 粗く丸いローファイのハイハット
synth-va-library-chip_hat = 短いノイズのチップ風ハイハット
synth-va-library-trash_hat = ざらざらと開いた荒いハイハット
synth-va-library-long_hat = 長く開いたハイハット。サビの広がりに
synth-va-library-pedal_hat = 足で閉じる柔らかいハイハット
synth-va-library-bell_ride = 中央を打つ、鐘のようなライド
synth-va-library-dark_ride = 暗く長く伸びるジャズのライド
synth-va-library-maracas = 粒の細かい短いマラカス
synth-va-library-cabasa = 金属の玉が擦れるカバサ
synth-va-library-jingle_bells = 雪の夜の鈴
synth-va-library-dark_crash = 暗く長いクラッシュ。バラードや劇伴に
synth-va-library-splash = 小さく短いスプラッシュ
synth-va-library-gong = 広がるように鳴る大きな銅鑼
synth-va-library-lofi_crash = 粗いビットのクラッシュ
synth-va-library-swell_cymbal = 撥で少しずつ大きくするシンバル。盛り上げに
synth-va-library-small_gong = 音程がしなる小さな銅鑼。京劇や道場の場面に
synth-va-library-rock_tom = 打点の立つロックのタム
synth-va-library-jazz_tom = 小さく丸いジャズのタム
synth-va-library-gate_tom = 残響を切り落とす 80 年代のタム
synth-va-library-tom_808 = 音程がゆるく落ちる 808 風のタム
synth-va-library-chip_tom = 矩形波のチップ風タム
synth-va-library-xylophone = 硬い木琴（シロフォン）。骸骨やコミカルな動きに
synth-va-library-soft_marimba = 毛糸の撥の丸いマリンバ。ミニマルな反復に
synth-va-library-hard_marimba = 硬い撥で輪郭の立つマリンバ
synth-va-library-balafon = ひょうたんの膜がびりつく西アフリカの木琴
synth-va-library-bright_steel_drum = 明るいスチールパン。南国の浜辺に
synth-va-library-taiko = 腹に響く大太鼓。合戦や祭りに
synth-va-library-taiko_rim = 太鼓の縁を打つ乾いた音
synth-va-library-taiko_ensemble = 広い空間で鳴る太鼓の群れ。大きな戦いに
synth-va-library-conga = 手のひらで打つコンガ
synth-va-library-bongo = 高く短いボンゴ
synth-va-library-djembe = 低い胴鳴りと鋭い打音のジャンベ
synth-va-library-tabla = 音程がしゃくり上がるタブラ
synth-va-library-wood_block = 中をくり抜いた木を打つウッドブロック
synth-va-library-temple_block = 丸く響く木魚。寺院や忍び足に
synth-va-library-timpani_mute = 手で止めて短く切るティンパニ
synth-va-library-bright_xylophone = 骨のように硬く乾いた木琴
synth-va-library-soft_bodhran = 手で低く響かせるバウロン。語りや行軍の場面に
synth-va-library-slap_conga = 指先で鋭く叩くスラップのコンガ
synth-va-library-low_bongo = 丸く響く大きいほうのボンゴ
synth-va-library-slap_djembe = 縁を鋭く叩くジャンベの高い音
synth-va-library-bass_tabla = 低い胴が唸りながらしゃくり上がるバヤ（タブラの左手の太鼓）
synth-va-library-white_noise_sweep = フランジャーでうねりながら昇るノイズ
synth-va-library-pitch_riser = 音程が駆け上がるライザー
synth-va-library-tension_riser = 細かく震えながら開く緊張のライザー
synth-va-library-sub_drop = 地の底へ落ちていく低音
synth-va-library-noise_down = 打った後に引いていくノイズ。展開の頭に
synth-va-library-big_impact = 予告編のような巨大な一撃
synth-va-library-metal_impact = 鉄の扉を打つような金属の一撃
synth-va-library-reverse_swell = 逆再生のように膨らんで切れるシンバル
synth-va-library-wind_noise = 吹きすさぶ風の音
synth-va-library-ocean_noise = 寄せては返す波の音
synth-va-library-sci_fi_drone = 機械の艦内のように唸る環境音
synth-va-library-alarm_fx = 2 つの高さを行き来する警報
synth-va-library-radio_fx = 乱れた無線の雑音

# 楽器の名前（tones/va/instruments.txt）。キーは synth-va-instrument-<名前>
synth-va-instrument-supersaw_lead = スーパーソウのリード
synth-va-instrument-analog_lead = アナログシンセのリード
synth-va-instrument-chip_lead = チップ風のリード
synth-va-instrument-wavetable_lead = ウェーブテーブルのリード
synth-va-instrument-synth_brass = シンセブラス
synth-va-instrument-flute = フルート
synth-va-instrument-rave_lead = レイヴのリード
synth-va-instrument-fm_lead = FM のリード
synth-va-instrument-electric_guitar = エレキギター
synth-va-instrument-acoustic_guitar = アコースティックギター
synth-va-instrument-synth_pluck = シンセプラック
synth-va-instrument-pizzicato = ピチカート
synth-va-instrument-harp = ハープ
synth-va-instrument-koto = 琴・箏
synth-va-instrument-bouzouki = ブズーキ
synth-va-instrument-mandolin = マンドリン
synth-va-instrument-lute = リュート
synth-va-instrument-sitar = シタール
synth-va-instrument-banjo = バンジョー
synth-va-instrument-ukulele = ウクレレ
synth-va-instrument-shamisen = 三味線
synth-va-instrument-pipa = 琵琶
synth-va-instrument-oud = ウード
synth-va-instrument-santur = サントゥール
synth-va-instrument-analog_pad = アナログパッド
synth-va-instrument-digital_pad = デジタルパッド
synth-va-instrument-dark_pad = 暗いパッド
synth-va-instrument-choir_pad = 声のパッド
synth-va-instrument-string_pad = ストリングスパッド
synth-va-instrument-rhythmic_pad = リズミカルなパッド
synth-va-instrument-supersaw_chord = スーパーソウの和音
synth-va-instrument-synth_stab = スタブ
synth-va-instrument-orchestra_hit = オーケストラヒット
synth-va-instrument-chip_chord = チップ風の和音
synth-va-instrument-music_box = オルゴール
synth-va-instrument-synth_bell = シンセベル
synth-va-instrument-glockenspiel = グロッケンシュピール（鉄琴）
synth-va-instrument-celesta = チェレスタ
synth-va-instrument-vibraphone = ビブラフォン
synth-va-instrument-bells = 鐘
synth-va-instrument-kalimba = カリンバ
synth-va-instrument-electric_piano = エレクトリックピアノ
synth-va-instrument-piano = ピアノ
synth-va-instrument-dulcimer = ダルシマー
synth-va-instrument-synth_keys = シンセキーボード
synth-va-instrument-organ = オルガン
synth-va-instrument-clavinet = クラビネット
synth-va-instrument-harpsichord = チェンバロ
synth-va-instrument-toy_piano = トイピアノ
synth-va-instrument-synth_voice = シンセボイス
synth-va-instrument-solo_voice = 独唱
synth-va-instrument-choir = 合唱
synth-va-instrument-violin = ヴァイオリン
synth-va-instrument-viola = ヴィオラ
synth-va-instrument-cello = チェロ
synth-va-instrument-string_ensemble = ストリングス（合奏）
synth-va-instrument-hurdy_gurdy = ハーディ・ガーディ
synth-va-instrument-contrabass = コントラバス
synth-va-instrument-synth_strings = シンセストリングス
synth-va-instrument-trumpet = トランペット
synth-va-instrument-horn = ホルン
synth-va-instrument-trombone = トロンボーン
synth-va-instrument-tuba = チューバ
synth-va-instrument-brass_ensemble = ブラス（合奏）
synth-va-instrument-flugelhorn = フリューゲルホルン
synth-va-instrument-tin_whistle = ティンホイッスル
synth-va-instrument-recorder = リコーダー
synth-va-instrument-bagpipe = バグパイプ
synth-va-instrument-accordion = アコーディオン
synth-va-instrument-pan_flute = パンフルート
synth-va-instrument-shakuhachi = 尺八
synth-va-instrument-shinobue = 篠笛
synth-va-instrument-bansuri = バーンスリー
synth-va-instrument-ocarina = オカリナ
synth-va-instrument-whistling = 口笛
synth-va-instrument-clarinet = クラリネット
synth-va-instrument-oboe = オーボエ
synth-va-instrument-bassoon = ファゴット
synth-va-instrument-saxophone = サックス
synth-va-instrument-harmonica = ハーモニカ
synth-va-instrument-melodica = 鍵盤ハーモニカ
synth-va-instrument-shawm = ショーム
synth-va-instrument-duduk = ドゥドゥク
synth-va-instrument-woodwind_ensemble = 木管（合奏）
synth-va-instrument-sub = サブベース
synth-va-instrument-synth_bass = シンセベース
synth-va-instrument-modern_bass = モダンベース
synth-va-instrument-chip_bass = チップ風のベース
synth-va-instrument-electric_bass = エレキベース
synth-va-instrument-acoustic_bass = ウッドベース
synth-va-instrument-acoustic_kick = 生のキック
synth-va-instrument-electronic_kick = 電子音のキック
synth-va-instrument-acoustic_snare = 生のスネア
synth-va-instrument-clap = クラップ
synth-va-instrument-cowbell = カウベル
synth-va-instrument-electronic_snare = 電子音のスネア
synth-va-instrument-closed_hat = クローズハイハット
synth-va-instrument-open_hat = オープンハイハット
synth-va-instrument-ride = ライドシンバル
synth-va-instrument-shaker = シェイカー
synth-va-instrument-tambourine = タンバリン
synth-va-instrument-cymbal = シンバル
synth-va-instrument-gong = 銅鑼
synth-va-instrument-acoustic_tom = 生のタム
synth-va-instrument-electronic_tom = 電子音のタム
synth-va-instrument-timpani = ティンパニ
synth-va-instrument-steel_drum = スチールパン
synth-va-instrument-marimba = マリンバ
synth-va-instrument-bodhran = バウロン
synth-va-instrument-xylophone = シロフォン（木琴）
synth-va-instrument-taiko = 和太鼓
synth-va-instrument-conga = コンガ
synth-va-instrument-bongo = ボンゴ
synth-va-instrument-djembe = ジャンベ
synth-va-instrument-tabla = タブラ
synth-va-instrument-wood_block = ウッドブロック
synth-va-instrument-riser = ライザー
synth-va-instrument-downer = 下降音
synth-va-instrument-impact = インパクト
synth-va-instrument-ambience = 環境音・信号音
