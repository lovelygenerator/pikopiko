# 拡張音源 va の説明（キーは `synth-<音源>`・`-tone-<番号>`・`-param-<名前>`・`-option-<名前>`・`-preset-<名前>`・`-library-<名前>`。
# pikopiko::synth::text_key）。build.rs（pikopiko-textgen）が表にして埋め込み、SynthSpec::description などが引く。
# どの言語も同じキーを持つ。

synth-va = バーチャルアナログ（アナログシンセを模した）音源。トランス・future bass などのシンセ音楽向け。スーパーソウ、FM、フィルター（フォルマント・弦楽器の胴の共鳴を含む）、弓のノイズ、2 つの LFO、ポリフォニック、サイドチェイン、ドラム、リバーブ、ディレイを持つ
synth-va-tone-0 = 鋸歯状波
synth-va-tone-1 = スーパーソウ(鋸歯状波7音を少しずつずらして重ね、左右に広げる。既定)
synth-va-tone-2 = 矩形波
synth-va-tone-3 = サイン波(サブベースなど)
synth-va-tone-4 = ホワイトノイズ(フィルターと組み合わせてライザーなどに使う)
synth-va-tone-5 = キック(音程が急降下するサイン波。鳴らした高さが最後の音程。o1 g 前後)。duck の起点になる
synth-va-tone-6 = クラップ(バンドパスを通したノイズ)
synth-va-tone-7 = ハイハット(ハイパスを通したノイズ。長さは decay。decay を長くするとオープン)
synth-va-tone-8 = スネア(胴鳴りのサイン波とハイパスを通したノイズを重ねる。長さは decay)
synth-va-tone-9 = タム(音程が少し下がるサイン波。鳴らした高さが音程)
synth-va-tone-10 = シンバル・ライド(6つの矩形波を金属的な比で重ね、ハイパスに通す。長さは decay)
synth-va-tone-11 = 808 系のキック(長く伸びるサイン波。鳴らした高さが音程で、ベースを兼ねられる。decay を長めに)。duck の起点になる
synth-va-tone-12 = FM(2 オペレーター。サイン波でサイン波の位相を動かす。ベル・オルゴール・マレット・エレピなど。fm_ratio・fm_index で音色を決める)
synth-va-tone-14 = サンプラー(VaSynth::set_sample で登録した録音を、音符の高さで鳴らす。エンベロープ・フィルター・エフェクトは普通の音色と同じ。smp でスロットを選び、smp_loop で繰り返し、smp_start で頭を切る。1 音ずつで、和音では 1 音目だけが鳴る)
synth-va-tone-15 = 多オペレーター FM(サイン波のオペレーター 2〜6 本をアルゴリズムでつなぐ。オペレーターごとに比・深さ・減衰を持つので、ベルや電気ピアノの整数倍でない倍音と、高い倍音から消える余韻が作れる。本数は fmx_ops、つなぎ方は fmx_algo)
synth-va-tone-16 = 加算合成(サイン波を最大 32 本、倍音として重ねる。倍音の数 add_n・音量の傾き add_tilt・高い倍音ほど速く消える度合い add_dtilt・倍音のずれ add_inh・ハンマーの打つ位置 add_hammer などの曲線で決める。ピアノのように 2.5kHz 以上の倍音まで必要な音向けで、ユニゾン fm_uni・fm_det は弦の数と離調に使う)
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
synth-va-param-pan = パン位置。0 = 左、8 = 中央、16 = 右
synth-va-param-gain = このトラックの音量(%)。v より細かいミックスの調整用
synth-va-param-duck = キック(@5)が鳴るたびに、このトラックの音量を沈める深さ(%)。サイドチェイン
synth-va-param-rev = リバーブへ送る量(%)
synth-va-param-dly = ディレイへ送る量(%)
synth-va-param-drive = 歪み(サチュレーション)。倍音が増えて太く、前に出る音になる。音量の前にかかるので、弾く強さによらず同じだけ歪む(tdrive も参照)
synth-va-param-sub = 1オクターブ下のサイン波を足す量(%)。フィルターを通さない重低音。音程のある音色だけ
synth-va-param-ftype = フィルターの種類。0 = ローパス、1 = ハイパス、2 = バンドパス、3 = ノッチ。cutoff・res・fenv はどれにも効く
synth-va-param-fslope = フィルターの傾き。0 = 12dB/oct、1 = 24dB/oct(2段重ね。急に削る)
synth-va-param-hpf = フィルターの前に通す、低音を削るハイパス(cutoff と同じ単位。0 = 使わない)。スーパーソウの低音を削ってベースと分けるのに使う
synth-va-param-pw = 矩形波(@2)のパルス幅(%)。50 = 普通の矩形波。小さいほど細く鼻にかかった音
synth-va-param-lfo_wave = LFO の波形。0 = サイン、1 = 三角、2 = のこぎり(下がる)、3 = 矩形、4 = ランダム(1周期ごとに値を取り直す)
synth-va-param-lfo_rate = LFO の速さ(0.1Hz 単位。50 = 5Hz)。lfo_sync が 0 のときに使う
synth-va-param-lfo_sync = LFO の1周期を16分音符の数で決める(曲のテンポに合わせる。4 = 4分音符、16 = 1小節)。0 = lfo_rate を使う
synth-va-param-lfo_depth = LFO の深さ(%)。0 = 使わない。100 のとき、音程 ±200セント、cutoff ±64、音量 0〜100%、パン ±8、パルス幅 ±45%、osc2_mix ±50%、FM の深さ ±5、母音 ±200(2つ分)
synth-va-param-lfo_dest = LFO で揺らす先。0 = 音程、1 = cutoff、2 = 音量、3 = パン、4 = パルス幅(@2)、5 = 2つ目の発振器の音量(osc2_mix)、6 = FM の深さ(@12)、7 = 母音(vowel)、8 = EQ の 1 バンド目の周波数(ワウ。eq_type を選ぶ)、9 = ウェーブテーブルの位置(wt_pos、@13)、10 = 共振(res)、11 = リバーブへの送り(rev)、12 = ディレイへの送り(dly)、13 = 歪みの量(tdrive)、14 = 2つ目の発振器の音程(osc2)、15 = ハードシンクの高さ(sync_pitch。sync を 1 にする。±24 半音)、16 = ノイズの層の量(noise。±50%)
synth-va-param-lfo_key = 1 = 新しい音のたびに LFO を頭から始める。0 = 曲の頭から止めずに回す(拍に合ったうねり)
synth-va-param-voices = スーパーソウ(@1)で重ねる鋸歯状波の数。多いほど厚い
synth-va-param-osc2 = 2つ目の発振器(層)。0 = なし、1 = 鋸歯状波、2 = 矩形波(pw に従う)、3 = サイン波。ドラム以外の音色に重なる
synth-va-param-osc2_oct = 2つ目の発振器のオクターブ。0 = 2つ下、2 = 同じ、4 = 2つ上
synth-va-param-osc2_fine = 2つ目の発振器の音程の微調整。50 = ずれなし、0〜100 で -50〜+50 セント(少しずらすとうなりで太くなる)
synth-va-param-osc2_mix = 2つ目の発振器の音量(%、1つ目に対して)
synth-va-param-cho = コーラスへ送る量(%)。少し遅らせて揺らした音を左右に重ね、広がりと揺れを出す
synth-va-param-duck_release = サイドチェインで沈めた音量が戻る速さ(10ms 単位)
synth-va-param-dly_steps = ディレイの間隔(16分音符の数)。3 = 付点8分。曲のテンポ(テンポ倍率を含む)に合わせる
synth-va-param-dly_fb = ディレイの繰り返しの多さ(%)
synth-va-param-rev_size = リバーブの残響の長さ
synth-va-param-master = 全体の音量(%)。最後にリミッターがかかる
synth-va-param-bass_boost = 全体の重低音(約90Hz 以下)を持ち上げる量(dB)
synth-va-param-sat = 全体にかける歪み。音圧を上げる。リミッターの手前でかかる
synth-va-param-cho_rate = コーラスの揺れの速さ(0.1Hz 単位。8 = 0.8Hz)
synth-va-param-cho_depth = コーラスの揺れの深さ(%)
synth-va-param-rev_pre = リバーブが鳴り始めるまでの遅れ(ミリ秒、プリディレイ)。元の音の輪郭を残したまま奥行きを出す
synth-va-param-rev_damp = リバーブの残響の高音の減り方(%)。大きいほど早く暗くなる
synth-va-param-dly_tone = ディレイが跳ね返るたびに高音を残す割合(%)。小さいほど早く暗くなる
synth-va-param-dly_lowcut = ディレイへ送る音の低音を削る(cutoff と同じ単位。0 = 削らない)。繰り返しで低音が濁るのを防ぐ
synth-va-param-duck_attack = サイドチェインで沈む速さ(ミリ秒)。小さいほど鋭く沈む(0 = 一瞬。音量の急な変化が歪みのように聞こえることがある)。沈み終わりと戻り始めの角も、この 0.8 倍の時間で丸める
synth-va-param-shimmer = シマー(%)。リバーブの残響を 1 オクターブ上へずらしてリバーブに戻し、残響がきらめきながら昇っていく。0 = なし。リバーブ(rev)を送ったトラックに効く
synth-va-param-phaser = フェイザーのかかり具合(%)。位相をずらした音を重ね、うねる谷を動かす。0 = なし
synth-va-param-ph_rate = フェイザーの揺れの速さ(0.1Hz 単位。5 = 0.5Hz)
synth-va-param-ph_fb = フェイザーの帰還(%)。大きいほど谷が深く鋭くなり、癖が強くなる
synth-va-param-flanger = フランジャーのかかり具合(%)。ごく短く遅らせた音を揺らしながら重ね、ジェット機のような音にする。0 = なし
synth-va-param-fl_rate = フランジャーの揺れの速さ(0.1Hz 単位。3 = 0.3Hz)
synth-va-param-fl_fb = フランジャーの帰還(%)。大きいほど金属的な響きが強くなる
synth-va-param-crush_bits = ビットクラッシャーのビット数。0 = なし、16〜1 で小さいほど粗くざらついた音
synth-va-param-crush_rate = ビットクラッシャーで音を取り直す速さ(100Hz 単位。80 = 8kHz)。0 = なし。小さいほどこもって金属的な響きが混ざる(ゲーム機らしい音)
synth-va-param-comp = コンプレッサーのかかり具合(%)。大きいほど低い所から強く抑えて音の粒をそろえ、抑えた分を持ち上げる。0 = なし
synth-va-param-comp_attack = コンプレッサーが抑え始める速さ(ミリ秒)。大きいほど音の出だしが抜けて、アタックが立つ
synth-va-param-comp_release = コンプレッサーが戻る速さ(10ms 単位。15 = 150ms)
synth-va-param-eq_freq = EQ の 1 バンド目の周波数(cutoff と同じ単位。0 = 20Hz、64 = 約 660Hz、127 = 約 20kHz)
synth-va-param-eq_gain = EQ の 1 バンド目で持ち上げる・削る量(24 = 0dB。0〜48 で -24〜+24dB)。24 = なし
synth-va-param-eq_q = EQ の 1 バンド目の幅(0.1 単位の Q。10 = 1.0)。大きいほど狭い帯域だけ変える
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
synth-va-param-poly = 1 = ポリフォニック：和音の音ごとに音量のエンベロープ・フィルターを持つ(重音・ディヴィジ・ピアノ向け。和音の一部を変えると、残る音は鳴り続け、外した音は release で消え、足した音だけが出だしから鳴る。離した音の余韻は次の音と重なる)。0 = パラフォニック(音の出だしと消え方を和音全体で共有。軽い)
synth-va-param-humanize = 音ごとのばらつき(%、poly=1 のとき)。和音の 2 音目から先を最大 25ms 遅らせ、音程を最大 ±8 セントずらす(合奏・重音らしさ)。毎回同じばらつき
synth-va-param-vel_cutoff = 強弱でフィルターの開きを変える量(0〜100)。v が 15 より小さいほどフィルターを閉じ、弱い音をこもらせる(金管・弦のように強く鳴らすほど明るくなる)。v15 の音は変えない。100 なら v12 で約 1 オクターブ、v8 で約 2.2 オクターブ閉じる
synth-va-param-eq_type = EQ の 1 バンド目の種類。0 = なし(eq_gain が 24 以外なら山型)、1 = 山型、2 = 低音シェルフ、3 = 高音シェルフ、4 = ローパス、5 = ハイパス、6 = ノッチ。1 バンド目の周波数・量・幅は eq_freq・eq_gain・eq_q
synth-va-param-eq_pre = EQ の 1 バンド目を歪み(tdrive)の前に置くか。0 = 後、1 = 前(歪ませる前に音を整える)
synth-va-param-eq2_type = EQ の 2 バンド目の種類(eq_type と同じ値)
synth-va-param-eq2_freq = EQ の 2 バンド目の周波数(cutoff と同じ単位)
synth-va-param-eq2_gain = EQ の 2 バンド目で持ち上げる・削る量(24 = 0dB。0〜48 で -24〜+24dB)。ローパス・ハイパス・ノッチでは使わない
synth-va-param-eq2_q = EQ の 2 バンド目の幅(0.1 単位の Q)
synth-va-param-eq2_pre = EQ の 2 バンド目を歪み(tdrive)の前に置くか。0 = 後、1 = 前
synth-va-param-eq3_type = EQ の 3 バンド目の種類(eq_type と同じ値)
synth-va-param-eq3_freq = EQ の 3 バンド目の周波数(cutoff と同じ単位)
synth-va-param-eq3_gain = EQ の 3 バンド目で持ち上げる・削る量(24 = 0dB。0〜48 で -24〜+24dB)。ローパス・ハイパス・ノッチでは使わない
synth-va-param-eq3_q = EQ の 3 バンド目の幅(0.1 単位の Q)
synth-va-param-eq3_pre = EQ の 3 バンド目を歪み(tdrive)の前に置くか。0 = 後、1 = 前
synth-va-param-eq4_type = EQ の 4 バンド目の種類(eq_type と同じ値)
synth-va-param-eq4_freq = EQ の 4 バンド目の周波数(cutoff と同じ単位)
synth-va-param-eq4_gain = EQ の 4 バンド目で持ち上げる・削る量(24 = 0dB。0〜48 で -24〜+24dB)。ローパス・ハイパス・ノッチでは使わない
synth-va-param-eq4_q = EQ の 4 バンド目の幅(0.1 単位の Q)
synth-va-param-eq4_pre = EQ の 4 バンド目を歪み(tdrive)の前に置くか。0 = 後、1 = 前
synth-va-param-tdrive = トラック単位の歪み(0 = なし)。音量のあとにかかるので、アンプのように強く弾くほど(v・エンベロープ)深く歪む。eqN_pre = 1 の EQ のバンドはこの前に入る
synth-va-param-tdrive_type = トラック単位の歪みの種類。0 = 柔らかい(tanh)、1 = 硬い、2 = 真空管風(非対称。温かい偶数次の倍音)、3 = ファズ
synth-va-param-drive_type = drive の種類(tdrive_type と同じ値)
synth-va-param-tdrive_os = トラック単位の歪みを 2 倍のレートで計算し、高い音の折り返し(耳障りな音)を減らす。0 = しない、1 = する
synth-va-param-ord_tdrive = トラックのエフェクトの順番で、歪み(tdrive)を置く位置(0〜9。小さいほど先、同じ値なら既定の順)。既定は 1。eqN_pre = 1 の EQ のバンドは歪みの直前に付いて動く
synth-va-param-ord_crush = ビットクラッシャーを置く位置(0〜9、既定 2)
synth-va-param-ord_eq = EQ(歪みの後のバンド)を置く位置(0〜9、既定 3)。歪みより小さくすると歪みの前でかかる
synth-va-param-ord_comp = コンプレッサーを置く位置(0〜9、既定 4)
synth-va-param-ord_phaser = フェイザーを置く位置(0〜9、既定 5)
synth-va-param-ord_flanger = フランジャーを置く位置(0〜9、既定 6)
synth-va-param-expr = 表情(0〜100、既定 100 = 変えない)。音量・フィルターの開き・弓のノイズ(bow・scratch)を 1 つで動かす。弓の圧力や息の強さのように、%expr=値,音長 で音符をまたいでなめらかに動かす。50 で約 -12dB、0 で無音
synth-va-param-grain = グラニュラーのかかり具合(%。0 = なし、100 = 粒の音だけ)。トラックの音を録り続け、細かい粒に切って位置・高さ・向き・左右をばらしながら重ね直す。刻んだベース(colour bass など)やアンビエントの雲に使う。粒の形は gr_* で決める
synth-va-param-gr_size = 粒の長さ(ミリ秒)。短いほど粒の一つ一つが聞こえるざらついた質感(5〜50 が目安)、長いと元の音の形が残る
synth-va-param-gr_density = 1 秒あたりの粒の数(1〜5000。gr_track・gr_sync・gr_count が 0 のとき)。数百以上にすると粒の並びがブザーのような音になる
synth-va-param-gr_sync = 粒を拍に合わせる(16 分音符 ÷ 値ごとに 1 粒。0 = 合わせない)。刻みのリズムになる
synth-va-param-gr_track = 粒を音の高さに合わせる(1 = 鳴らしている音の 1 周期ごとに 1 粒。和音なら 1 音目)。粒の並ぶ速さが音の高さになり、和音の進行に沿って音程感のある質感になる。gr_sync・gr_density より優先
synth-va-param-gr_pos = 粒を読む位置(%)。0 = いま鳴っている音、100 = 録ってある中でいちばん古い音(約 3 秒前)。%gr_pos=値,音長 で動かせる
synth-va-param-gr_spread = 粒を読む位置のばらつき(%。100 で前後 0.5 秒)
synth-va-param-gr_pitch = 粒の中の高さ(半音、24 = ずれなし、36 で 1 オクターブ上)。gr_track では音の高さを変えずに、声の明るさ(フォルマント)のように効く
synth-va-param-gr_jitter = 粒ごとの高さのばらつき(セント)。少し入れると合唱のように広がる
synth-va-param-gr_rev = 粒を逆再生にする割合(%)
synth-va-param-gr_width = 粒の左右の広がり(%)
synth-va-param-gr_freeze = 凍結(1 = 録るのを止め、その時の音を素材に鳴らし続ける)
synth-va-param-ord_grain = グラニュラーを置く位置(0〜9、既定 0 = 先頭)
synth-va-param-gr_count = 粒を重なる数で出す(1 以上 = 同時に鳴る粒がこの数になるよう、粒の長さ ÷ 値ごとに 1 粒。粒の長さを変えても濃さが変わらない)。gr_track・gr_sync が 0 のとき
synth-va-param-gr_chord = コードモード(粒ごとの高さをコードの音から選ぶ。0 = なし、1 = オクターブ、2 = 5 度、3 = メジャー、4 = マイナー、5 = sus4、6 = メジャー 7th、7 = マイナー 7th、8 = セブンス、9 = add9、10 = マイナー 9th、11 = 5 度の積み重ね)。高い音域に散らばるきらめきや粒のアルペジオになる
synth-va-param-gr_crange = コードモードの音域(1/4 オクターブ単位、4 = 1 オクターブ、16 = 4 オクターブ)
synth-va-param-gr_strum = コードの音の選び方(0 = ランダム、1 = 上がる、2 = 下がる、3 = 往復)。gr_sync と合わせると粒のアルペジオになる
synth-va-param-gr_atk = 粒の立ち上がりの長さ(粒の長さに対する %)。0 でアタックの立った粒
synth-va-param-gr_dcy = 粒の消え際の長さ(粒の長さに対する %)。立ち上がりと合わせて 100 を超えると割合を保って縮める
synth-va-param-gr_curve = 粒の立ち上がり・消え際の曲がり具合(50 = なめらか、小さいほど早く立ち上がる鋭い形、大きいほど柔らかい形)
synth-va-param-gr_tjit = 粒を出すタイミングのばらつき(粒の間隔に対する %)。0 で一定
synth-va-param-gr_ljit = 粒ごとの音量のばらつき(%)。きらめきがまたたくようになる
synth-va-param-gr_align = 位相合わせ(1 = 粒の読み始めを鳴らしている音の 1 周期にそろえる)。gr_track の音程感がはっきりする
synth-va-param-harm = ハーモナイザー：音程をずらした声を元の音に重ねる量(0〜100%、0 でなし)。元の音はいつも残る
synth-va-param-harm_mode = ハーモナイザーのずらし方(0 = 半音の固定、1 = harm_key・harm_scale のスケールに追従して調に収める)
synth-va-param-harm_int = ハーモナイザー 1 声目のずれ(0〜48、24 = なし)。スケール追従ではスケールの段数(+2 = 3 度、+4 = 5 度、+7 = 1 オクターブ)、固定では半音
synth-va-param-harm_int2 = ハーモナイザー 2 声目のずれ(0〜48、24 = 2 声目を鳴らさない)。単位は harm_int と同じ
synth-va-param-harm_key = ハーモナイザーのスケールの主音(0〜11、0 = C、1 = C#…)
synth-va-param-harm_scale = ハーモナイザーのスケール(0 = メジャー、1 = ナチュラルマイナー、2 = ドリアン、3 = ミクソリディアン、4 = ハーモニックマイナー、5 = メジャーペンタトニック、6 = マイナーペンタトニック)
synth-va-param-harm_det = ハーモナイザーの声のデチューン(0〜50 セント。1 声目は上、2 声目は下へ)。重ねた声に厚みが出る
synth-va-param-harm_width = ハーモナイザーの 2 声の左右の広がり(0〜100、0 でどちらも中央)
synth-va-param-ord_harm = ハーモナイザーを置く位置(0〜9、既定 7 = 最後)
synth-va-param-mbc = トラックのマルチバンドコンプ(0〜100、0 でなし)。音を低・中・高の 3 つの帯域に分け、帯域ごとに大きい音を下げ、小さい音を持ち上げる(OTT 風)。大きいほど強くかかる
synth-va-param-mbc_low = マルチバンドコンプの下の分け目(40〜400Hz)
synth-va-param-mbc_high = マルチバンドコンプの上の分け目(1000〜8000Hz)
synth-va-param-mbc_speed = マルチバンドコンプの動きの速さ(1〜100、50 が基準。大きいほどアタック・リリースが速い)
synth-va-param-ord_mbc = マルチバンドコンプを置く位置(0〜9、既定 4 = コンプレッサーの直後)
synth-va-param-mst_mbc = 全体の音にかけるマルチバンドコンプ(リミッターの前。0〜100、0 でなし)。音は mbc と同じで、全体にかかる
synth-va-param-mst_mbc_low = 全体のマルチバンドコンプの下の分け目(40〜400Hz)
synth-va-param-mst_mbc_high = 全体のマルチバンドコンプの上の分け目(1000〜8000Hz)
synth-va-param-wt = ウェーブテーブルの表(0〜8：0 のこぎり↔矩形、1 パルス幅の掃引、2 母音、3 うなり、4 デジタル、5 オルガン、6 ガラス、7 FM 風、8 @wave で書いた波形)。@13 で使う
synth-va-param-wt_pos = 表の中の位置(0〜100)。LFO(lfo_dest 9)や %wt_pos=100,2 の時間変化で動かすと、ダブステップのうなりになる
synth-va-param-fm_uni = FM の声の数(1〜4、1 で今までと同じ 1 声)。ずらした FM の声を重ね、width で左右に広げる
synth-va-param-fm_det = FM のユニゾンのずらし(0〜100)。声どうしの音程の離れ方(最大で約 60 セント)
synth-va-param-fm_drift = FM のドリフト(0〜100、0 でなし)。声ごとに音程がゆっくり不規則に揺れて(最大で約 12 セント)、綺麗すぎる音をなじませる
synth-va-param-bus = バス：このトラックの音を、全体へ出す前に別のトラックのエフェクトに通す(0 で全体へ直接、1〜32 でそのトラックの番号（1 = A、2 = B、…。トラック名の順）。自分より後ろのトラックだけ)。送り先の eq・comp・tdrive・mbc などが合計に効くので、ドラムやパッドのバスにできる
synth-va-param-smp = サンプラーのスロット(0〜7)。@14 が鳴らす、set_sample で登録した録音を選ぶ
synth-va-param-smp_loop = サンプラーの繰り返し(0 で 1 回だけ、1 で録音の全体を繰り返す)
synth-va-param-smp_start = サンプラーの開始位置(0〜100%)。録音の頭を切る
synth-va-param-rrev = 逆再生リバーブの量(0〜100、0 でなし)。音の頭の直前に、リバーブの尾が逆向きに膨らむ。曲の最初の `#synth va` に rrev_lead（ミリ秒）を書いたときだけ効く。和音はまとめて 1 つの膨らみ
synth-va-param-rrev_len = 逆再生リバーブの膨らみの長さ(20〜500 ミリ秒、rrev_lead を超える分は切り詰める)。長いほど処理が重い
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
synth-va-library-hat_closed = クローズのハイハット
synth-va-library-hat_open = オープンのハイハット
synth-va-library-ride = ライドシンバル
synth-va-library-crash = クラッシュシンバル
synth-va-library-tom = タム（鳴らした高さが音程）
synth-va-library-fb_chord = future bass のワブルの和音。スーパーソウを 8 分音符で音量とフィルターを一緒に揺らし（曲のテンポに合う）、キックに合わせて深く沈む。和音 'c e g' で鳴らす
synth-va-library-fb_stab = future bass の明るい和音の刻み。出だしで少し上から滑り込み、キックに合わせて深く沈む
synth-va-library-kawaii_pluck = 頭で 1 オクターブ上から跳ねる、細いパルスのかわいいプラック
synth-va-library-pitch_drop_lead = 1 オクターブ上から落ちてくるスーパーソウのリード（pdecay で落ちる速さ）
synth-va-library-music_box = オルゴール（FM、3.5 倍の比で金属的な響き）。高い音域（o6 前後）で
synth-va-library-fm_bell = 長く響くベル（FM）
synth-va-library-mallet = 叩いた瞬間だけ明るいマレット（FM）
synth-va-library-e_piano = 柔らかいエレピ（FM）。和音で
synth-va-library-vocal_lead = 声のようなリード（フォルマント）。母音が 2 小節でゆっくり揺れる。%vowel で母音を変える
synth-va-library-vocal_chop = 短く切ったボーカルチョップの代わり（フォルマント、高めの声）。%vowel=値 で母音を音ごとに変える
synth-va-library-violin = ヴァイオリン(胴の共鳴・弓のノイズ)。ビブラートは伸ばした音の途中から深くなる。つないだ音(&)やポルタメントで滑らかに
synth-va-library-violin_double = ヴァイオリンの重音(ポリフォニック)。'd a'2 のように和音で書くと、音ごとに少しずれて鳴る。2 本の弦を同時に弾く感じに、弓の音を強め、胴の響きを少し抑え、左右に広げてある
synth-va-library-viola = ヴィオラ(ヴァイオリンより大きな胴で、少し暗い音)
synth-va-library-cello = チェロ(大きな胴、ゆっくりしたビブラート)。o2〜o4 で
synth-va-library-string_section = 弦の合奏(ポリフォニック、音ごとのばらつき)。和音の一部を変えると、変えた音だけが新しく鳴る(ディヴィジ)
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
synth-va-library-wt_saw_lead = ウェーブテーブルのリード。鳴り始めにのこぎり波から矩形波へ移る（wt_pos を 0 から 100 へ動かす）
synth-va-library-wt_vowel_lead = 母音のような表を使うウェーブテーブルのリード。鳴り始めに明るい位置へ滑る
synth-va-library-wt_pwm_lead = パルス幅が変わる表の位置を LFO（@13 と lfo_dest=9）でゆっくり動かす、動きのある厚いリード
synth-va-library-wt_organ_lead = ドローバーオルガンの表を 1 声で鳴らす素直なリード
synth-va-library-wt_fm_lead = FM のような明るい表。鳴らしたあとに開いていくきらびやかなリード
synth-va-library-saw_pluck = フィルターが一瞬開いて閉じる鋸歯状波のプラック。16 分のアルペジオ向け
synth-va-library-soft_pad = ゆっくり立ち上がる柔らかいパッド。全音符の和音で背景に
synth-va-library-pluck_bass = フィルターで頭を立てたベース。サブオシレーターで低音を足し、8 分のリフ向け
synth-va-library-square_bass = 矩形波のベース。少し丸めてサブオシレーターを足した、輪郭の分かるベース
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
synth-va-library-sweep_up = 呼んだところから 4 小節かけてフィルターが開くノイズの上昇。展開の前に
synth-va-library-down_sweep = 呼んだところから 4 小節かけてフィルターが閉じるノイズの下降。盛り上がりの後の落ちに

# 組み込みの音色集のファイルのコメントの行（MCP の get_tones で本文を表示の言語にするとき差し替える）。キーは synth-<音源>-tonefile-<ファイル>-<何番目のコメントか>。日本語はファイルのコメントと同じにする
synth-va-tonefile-all-1 = va の音色集をまとめて読む（#include "@va/all"）
synth-va-tonefile-bass-1 = va の音色集：ベース（#include "@va/bass"）。o2 前後で使う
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
synth-va-tonefile-guitar-1 = va の音色集：ギター（#include "@va/guitar"）。o3〜o5 の旋律とリフで使う。歪ませた音と、ほかの歪ませた音色の後に足すキャビネットの EQ
synth-va-tonefile-hat-1 = va の音色集：ハイハットとライド（#include "@va/hat"）
synth-va-tonefile-keys-1 = va の音色集：鍵盤（#include "@va/keys"）。和音と単音で使う
synth-va-tonefile-kick-1 = va の音色集：キック（#include "@va/kick"）
synth-va-tonefile-lead-1 = va の音色集：リード（#include "@va/lead"）。o5 前後で使う
synth-va-tonefile-pad-1 = va の音色集：パッド（#include "@va/pad"）。和音で使う
synth-va-tonefile-pad-2 = グラニュラー：コードの粒のきらめき（粒の高さをコードの音から選ぶ）
synth-va-tonefile-pad-3 = グラニュラー：アンビエントの雲
synth-va-tonefile-pluck-1 = va の音色集：プラック（#include "@va/pluck"）。アルペジオ向け
synth-va-tonefile-snare-1 = va の音色集：スネアとクラップ（#include "@va/snare"）
synth-va-tonefile-strings-1 = va の音色集：弦楽器（#include "@va/strings"）。胴の共鳴と弓のノイズ。旋律と合奏で使う
synth-va-tonefile-tom-1 = va の音色集：タム（#include "@va/tom"）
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
synth-va-param-tape = テープ風（0〜100、0 でなし）。トラックの合成後の音（ドラムのサンプルも）に、ワウ・フラッターの音程の揺れ、高域の丸め、柔らかい飽和をかける。続く 4 つは各部分の倍率（100 が標準）
synth-va-param-tape_wow = テープのワウ、ゆっくりした音程の揺れ（0〜200、%tape に対する倍率、100 が標準、0 で切る）
synth-va-param-tape_flutter = テープのフラッター、細かく速い音程の揺れ（0〜200、%tape に対する倍率、100 が標準、0 で切る）
synth-va-param-tape_sat = テープの飽和（0〜200、%tape に対する倍率、100 が標準、0 で切る）
synth-va-param-tape_tone = テープの高域の丸め（0〜200、%tape に対する倍率。大きいほど暗くなる、0 で高域を残す）
synth-va-param-ord_tape = テープ風の並ぶ位置（0〜9、既定 9 = 最後）
synth-va-param-tstop = テープストップ（0〜100、0 でなし）。音がだんだん遅く・低くなって止まる。100 で完全に止まる。%tstop=100,8 のように時間で動かす。0 に戻すとテープが走り出して元に戻る
synth-va-param-ord_tstop = テープストップの並ぶ位置（0〜9、既定 8 = テープ風の直前）
synth-va-param-mst_crk = マスターのレコードのクラックル（0〜100、0 でなし）。粒の多さ：1 秒あたり 50 で 10 個、100 で 40 個ほど
synth-va-param-mst_crk_lvl = クラックルの粒の大きさ（0〜100）
synth-va-param-mst_crk_big = クラックルのうち、低い音を含む大きい粒（ポップ）の割合（0〜100、%）
synth-va-param-rot = ロータリー（回転スピーカー）の混ぜ具合（0〜100、0 でなし）。高域のホーンと低域のドラムが別々の速さで回り、音量とドップラーで揺れるステレオの音にする
synth-va-param-rot_speed = ロータリーの回転の速さ（0〜100：0 が遅い（コラール）、100 が速い（トレモロ））。回転は徐々に加速・減速するので、曲の途中で変えると速度切り替えのスイッチを入れた音になる
synth-va-param-rot_horn = ロータリーのホーン（高域）とドラム（低域）の割合（0〜100、50 で半々、100 でホーンだけ）
synth-va-param-ord_rot = ロータリーの並ぶ位置（0〜9、既定 8 ＝テープストップの直前）
synth-va-param-ts_atk = トランジェントシェイパーのアタック（0〜200、100 で変えない。小さいと立ち上がりを丸め、大きいと立ち上がりを強める）。ts_atk と ts_sus がどちらも 100 ならかけない
synth-va-param-ts_sus = トランジェントシェイパーのサステイン（0〜200、100 で変えない。小さいと余韻を短く、大きいと長くする）
synth-va-param-ord_ts = トランジェントシェイパーの並ぶ位置（0〜9、既定 4 ＝コンプの直前）
synth-va-param-fold = ウェーブフォルダーの強さ（0〜100、0 でなし）。上限を超えた波形を潰さず折り返して倍音を足す（ダブステップ・ニューロの低音、ウェストコースト系のリード）
synth-va-param-fold_sym = ウェーブフォルダーの非対称（0〜100）。偶数次の倍音が出る
synth-va-param-ord_fold = ウェーブフォルダーの並ぶ位置（0〜9、既定 1 ＝歪みの直前）
synth-va-param-comb = コムフィルターの混ぜ具合（0〜100、0 でなし）。鳴らしている音の高さに合わせた共鳴で、金属的な響き・弦をはじいたような共鳴を作る
synth-va-param-comb_fb = コムフィルターの帰還（0〜99）。大きいほど長く響く
synth-va-param-comb_neg = コムフィルターの帰還を逆相にする（0 か 1）。1 で奇数次の倍音が強い、中空のような音
synth-va-param-comb_track = コムフィルターを鳴らしている音の高さに合わせる（0 か 1、既定 1）。0 なら comb_hz の固定
synth-va-param-comb_hz = コムフィルターの固定の周波数（Hz、20〜2000、既定 220）。comb_track が 0 のとき、または鳴らしている音がないとき使う
synth-va-param-ord_comb = コムフィルターの並ぶ位置（0〜9、既定 6 ＝フランジャーの直後）
synth-va-param-mute = ブリッジミュートの量（0〜100、既定 0）。音ごとにフィルターを閉じ、減衰と消えるまでを短くする
synth-va-param-mute_vel = 強く弾いた音（v が大きい音）がミュートから逃れる度合い（0〜100、既定 0）。刻みの中のアクセントの音だけを開ける
synth-va-param-nharm = ギターのハーモニクス（0〜3、既定 0）。1 = 12 フレット（2 倍）、2 = 7 フレット（3 倍）、3 = 5 フレット（4 倍）。開放弦の高さで書くと、その倍音が鳴る
synth-va-param-nharm_mix = ハーモニクスの帯域と元の音の混ぜ具合（0〜100、既定 100）
synth-va-param-fbk = アンプのフィードバックの量（0〜100、既定 0）。伸ばした音の 1 オクターブ上の倍音が、歪みの前でゆっくり育つ
synth-va-param-fbk_time = フィードバックが育ち始めるまでの時間（ミリ秒、50〜4000、既定 800）
synth-va-param-gr_src = グラニュラーの粒を読む元（0〜8、既定 0）。0 はトラックの音。1〜8 はサンプラーのスロット（値 − 1）の録音から粒を読み、入力は録らない。gr_pos は録音の中の位置（割合）になる。スロットが空なら粒は鳴らない
synth-va-param-gr_voices = グラニュラーの和音の音ごとの粒（0 か 1、既定 0）。1 なら粒ごとに鳴っている和音の音を 1 つ選び（gr_strum の並び）、その音の高さに合わせる（0 は 1 音目だけ）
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
synth-va-param-rev_low = リバーブの低域の持ち上げ(0〜100、既定 0)。残響の 250Hz 以下だけを強め、ホールの低い響きを足す。高音を落とす rev_damp と組み合わせる
synth-va-param-pedal = ダンパーペダル(0〜1、既定 0)。1 で踏み、踏んでいる間は離した音も消えずに鳴り続け(ポリフォニック `%poly=1` のみ)、0 に戻すと離す。同時に持てる音は 16
synth-va-param-poly_norm = 重ねた音の大きさのそろえ方(0〜100、既定 100)。100 で重ねた数の平方根で割り、0 で割らない(ペダルで音が溜まるピアノは小さめにする)。ポリフォニックのみ
synth-va-param-reso = 弦の共鳴の送り(0〜100、既定 0)。鳴っている音に反応して 88 本の弦が共鳴する響きを足す。ダンパーが上がっている弦だけが鳴る(ペダル `%pedal=1` を踏んでいれば全部、踏んでいなければ鍵を押さえている弦だけ)。低い弦ほど長く鳴り、和音が溜まるほど濃くなる
synth-va-param-reso_decay = 弦の共鳴の長さ(0〜100、既定 50。約 0.5〜8 秒)。音源全体で 1 つ
synth-va-param-add_tilt_key = 加算合成(@16)の音域による倍音の傾きの変化(0〜100、既定 50＝変えない)。大きいほど、高い音で傾きが急に(純音に近く)、低い音でゆるやかに(倍音が豊かに)なる。高い側は 1 オクターブあたり (値−50)×0.2dB、低い側はその 1/4
synth-va-param-add_inh_key = 加算合成(@16)の音域による非調和性の変化(0〜100、既定 50＝変えない)。大きいほど、高い音で倍音のずれが大きく、低い音で小さくなる。1 オクターブあたり 2^((値−50)/25) 倍
synth-va-param-mod1_src = モジュレーションのスロット1のソース。0 = なし、1 = LFO 1、2 = LFO 2、3 = 音量のエンベロープ、4 = フィルターのエンベロープ、5 = 強弱(v)、6 = 鍵盤の高さ(C4 が 0)、7 = 音ごとの乱数、8 = 表情(expr)、9 = 汎用のエンベロープ 1(menv1)、10 = 汎用のエンベロープ 2(menv2。9・10 はポリフォニックでは 0)、11 = ステップ変調(step_*。ポリフォニックでも効く)、12 = 多段エンベロープ(mseg_*。ポリフォニックでは 0)
synth-va-param-mod1_dst = スロット1の行き先(lfo_dest と同じ。0〜16)
synth-va-param-mod1_amt = スロット1の深さ。100 = 効かない、200 = +100%、0 = -100%
synth-va-param-mod2_src = モジュレーションのスロット2のソース。0 = なし、1 = LFO 1、2 = LFO 2、3 = 音量のエンベロープ、4 = フィルターのエンベロープ、5 = 強弱(v)、6 = 鍵盤の高さ(C4 が 0)、7 = 音ごとの乱数、8 = 表情(expr)、9 = 汎用のエンベロープ 1(menv1)、10 = 汎用のエンベロープ 2(menv2。9・10 はポリフォニックでは 0)、11 = ステップ変調(step_*。ポリフォニックでも効く)、12 = 多段エンベロープ(mseg_*。ポリフォニックでは 0)
synth-va-param-mod2_dst = スロット2の行き先(lfo_dest と同じ。0〜16)
synth-va-param-mod2_amt = スロット2の深さ。100 = 効かない、200 = +100%、0 = -100%
synth-va-param-mod3_src = モジュレーションのスロット3のソース。0 = なし、1 = LFO 1、2 = LFO 2、3 = 音量のエンベロープ、4 = フィルターのエンベロープ、5 = 強弱(v)、6 = 鍵盤の高さ(C4 が 0)、7 = 音ごとの乱数、8 = 表情(expr)、9 = 汎用のエンベロープ 1(menv1)、10 = 汎用のエンベロープ 2(menv2。9・10 はポリフォニックでは 0)、11 = ステップ変調(step_*。ポリフォニックでも効く)、12 = 多段エンベロープ(mseg_*。ポリフォニックでは 0)
synth-va-param-mod3_dst = スロット3の行き先(lfo_dest と同じ。0〜16)
synth-va-param-mod3_amt = スロット3の深さ。100 = 効かない、200 = +100%、0 = -100%
synth-va-param-mod4_src = モジュレーションのスロット4のソース。0 = なし、1 = LFO 1、2 = LFO 2、3 = 音量のエンベロープ、4 = フィルターのエンベロープ、5 = 強弱(v)、6 = 鍵盤の高さ(C4 が 0)、7 = 音ごとの乱数、8 = 表情(expr)、9 = 汎用のエンベロープ 1(menv1)、10 = 汎用のエンベロープ 2(menv2。9・10 はポリフォニックでは 0)、11 = ステップ変調(step_*。ポリフォニックでも効く)、12 = 多段エンベロープ(mseg_*。ポリフォニックでは 0)
synth-va-param-mod4_dst = スロット4の行き先(lfo_dest と同じ。0〜16)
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
synth-va-param-dly_mode = ディレイの種類(0〜2、既定 0)。0 = ピンポン(左右に交互に跳ね返る)、1 = 左右が独立(それぞれが自分の線へ戻る。dly_steps_r で右の間隔を変えられる)、2 = テープ(ピンポンに、ゆっくりした揺れと帰還の歪みを足す)
synth-va-param-dly_steps_r = 右のディレイの間隔(16 分音符の数、0〜16、既定 0)。0 は dly_steps と同じ。dly_mode 1 のときに左右の間隔を変えて広がりを作る
synth-va-param-dly_feel = ディレイの拍の割り方(0〜2、既定 0)。0 = そのまま、1 = 付点(1.5 倍)、2 = 3 連(2/3 倍)
synth-va-param-dly_wow = ディレイの揺れの深さ(0〜100、既定 0)。時間をゆっくり揺らして、テープの味を出す。dly_mode 2 では 0 でも少し揺れる
synth-va-param-dly_sat = ディレイの帰還の歪み(0〜100、既定 0)。繰り返すほど丸く暖かくなる。dly_mode 2 では 0 でも少しかかる
synth-va-param-rev_type = リバーブの種類(0〜4、既定 0)。0 = ルーム(今までの響き)、1 = プレート(遅れが短く密で、きらめく響き)、2 = ゲート(送られた音が途切れてから rev_len だけ響かせてぶつっと切る)、3 = リバース(送られた音を rev_len ごとに逆向きにして響かせる。1 区間ぶん遅れて、鳴り終わりに向かって大きくなる)、4 = ホール(長くなめらかな残響。rev_size で 1.2〜6 秒)
synth-va-param-rev_len = ゲートの長さ・リバースの区間(10ms 単位、1〜100、既定 30)。rev_type 2 では音が途切れてから響かせる長さ、3 では逆向きにする区間の長さ。0 〜 1 秒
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
synth-va-param-gate_th = ノイズゲートのしきい値(0〜100、既定 0 = 使わない)。音が小さくなるとゲートが閉じて、余韻や雑音を切る
synth-va-param-gate_rel = ノイズゲートが閉じる速さ(10ms 単位、1〜100、既定 20)。大きいほどゆっくり閉じる
synth-va-param-ord_gate = ノイズゲートがかかる順番(0〜9、既定 0)。値の小さいものから先にかかる
synth-va-param-deess = ディエッサーの効き(0〜100、既定 0 = 使わない)。高域が大きいときだけ、その帯域を絞る
synth-va-param-deess_freq = ディエッサーが絞る帯域の下限(0〜127、既定 100。cutoff と同じ目盛り)
synth-va-param-deess_th = ディエッサーのしきい値(1〜100、既定 30)。小さいほど小さな高域から絞る
synth-va-param-ord_deess = ディエッサーがかかる順番(0〜9、既定 5)
synth-va-param-exc = エキサイターの量(0〜100、既定 0 = 使わない)。高域を歪ませて作った倍音を足し、艶と抜けを出す
synth-va-param-exc_freq = エキサイターが倍音を作る帯域の下限(0〜127、既定 90。cutoff と同じ目盛り)
synth-va-param-ord_exc = エキサイターがかかる順番(0〜9、既定 6)
synth-va-param-img = ステレオの広がり(0〜200、既定 100 = そのまま)。0 でモノ、200 でサイド(左右の差)を 2 倍
synth-va-param-img_mono = このカットオフより下のサイドを消して、低音をモノにまとめる(0〜127、既定 0 = 使わない。cutoff と同じ目盛り)
synth-va-param-ord_img = ステレオイメージャーがかかる順番(0〜9、既定 9)
synth-va-param-fshift = 周波数シフターのずらす量(0〜200、既定 100 = 0Hz。1 目盛り 4Hz で、0 が -400Hz、200 が +400Hz)。倍音の比が崩れて金属的に響く
synth-va-param-fshift_mix = 周波数シフターでずらした音の割合(0〜100、既定 50)。0 ならずらさない
synth-va-param-fshift_fb = 周波数シフターのフィードバック(0〜95、既定 0)。ずらした音を入力へ戻し、`fshift` Hz ずつ階段状に上がる渦にする(ライザー向け)
synth-va-param-ord_fshift = 周波数シフターがかかる順番(0〜9、既定 7)
synth-va-param-stut = スタッター。直近の音を、音長の分母で指定した長さ（0〜96、既定 0 = 何もしない）で繰り返す。16 なら 16 分音符、12 なら 3 連符。入れた瞬間から録り、録り終えたら同じ区間を繰り返す。長さの上限は約 2 秒
synth-va-param-stut_gate = スタッターの 1 回の繰り返しのうち鳴らす長さの割合(1〜100、既定 100)。残りは休みで、ゲートのかかった刻みになる
synth-va-param-stut_dot = スタッターの長さの付点(0〜2、既定 0)。1 で 1.5 倍(付点)、2 で 1.75 倍(複付点)
synth-va-param-gate_hold = ノイズゲートのホールド(10ms 単位、0〜100、既定 0)。しきい値を下回っても、この時間だけ開いたままにしてから閉じ始める
synth-va-param-step_key = 1 にすると、新しい音ごとにステップ変調を 1 つ目から始め直す(0〜1、既定 0 = 曲に合わせて回り続ける)
synth-va-param-ord_stut = スタッターがかかる順番(0〜9、既定 9)
synth-va-param-smp_end = サンプラーの終了位置(0〜100%、既定 100 = 最後まで)。100 未満にすると smp_start〜smp_end の区間だけを鳴らす(スライス。繰り返しも区間の中)。終わりは 1ms でなめらかに切る
