//! エフェクトを並べてかけるチェーン（[`FxChain`]）と、既定の並び（トラック・マスター）。
//!
//! 何のためにあるか：チェーンを作る（エフェクトを並べ、MML から順番を変える口を付ける）ことと、
//! 1 サンプルずつかける（使っていないエフェクトを飛ばし、入力が変わらないあいだ `update` を省く）ことを
//! 受け持つ。エフェクトの種類の一覧と振り分けは `mod.rs` の [`FxSlot`] にある。

use super::*;

/// トラックのエフェクトを並べた順にかけるチェーン。メソッドをつないで作る。
///
/// 作るとき（メソッドをつなぐとき）に並べ、音を作る途中では並べ替えない・増やさない。
pub(crate) struct FxChain {
    /// 枠（[`MAX_FX`] 個）。ヒープに置く：枠を全部並べると 45 KB ほどあり、メソッドをつなぐたびに
    /// 値で受け渡すと、最適化しないビルドでは呼び出しごとにスタックへ写しが積まれる。既定のチェーン
    /// （[`FxChain::standard`]）だけで数 MB になり、主スレッドのスタックが 1 MB の Windows で
    /// あふれていた。枠を確保するのは作るときだけで、音を作る途中では確保しない。
    slots: Box<[Option<FxSlot>]>,
    /// 枠ごとの「並ぶ位置」を読むパラメータの番号（[`FxChain::order_by`]）。どの枠にもなければ、
    /// 並べた順のまま（マスターのチェーン）。
    order: [Option<u16>; MAX_FX],
    /// 並べ替えを使うか（どれかの枠に `order` がある）。
    ordered: bool,
    /// 最後に並べた時の枠ごとの順番の値（[`FxChain::sort_key`]）。変わったときだけ並べ直す。
    keys: [u32; MAX_FX],
    /// 今かける順（枠の添字の並び）。
    perm: [u8; MAX_FX],
    /// 並べた枠の数。
    len: usize,
    /// 最後に `update` を呼んだときの入力の鍵。同じ鍵のあいだは `update` と並べ直しを飛ばす。
    last_key: Option<ParamsKey>,
    /// 最後の `update` の結果から作った、かける枠の添字（かける順）。同じ鍵のあいだはこれだけを回し、
    /// 使っていない枠を見回さない。
    run: [u8; MAX_FX],
    /// `run` の有効な数。
    run_n: usize,
}

impl FxChain {
    /// 空のチェーン（何もかけない）。
    pub(crate) fn new() -> Self {
        FxChain {
            slots: (0..MAX_FX).map(|_| None).collect(),
            order: [None; MAX_FX],
            ordered: false,
            keys: [u32::MAX; MAX_FX],
            perm: core::array::from_fn(|i| i as u8),
            len: 0,
            last_key: None,
            run: [0; MAX_FX],
            run_n: 0,
        }
    }

    /// `va` のトラックの既定のチェーン（グラニュラー → EQ（歪みの前のバンド）→ 歪み →
    /// ビットクラッシャー → EQ（歪みの後のバンド）→ コンプレッサー → フェイザー → フランジャー）。
    /// 発振器の音を粒に切ってから（colour bass などで、刻んだ音を歪みとコンプで太らせる流れ）、
    /// 歪ませる前に音を整え（ギターのアンプの前段）、歪ませ、音を粗くしてから音色を整え
    /// （キャビネット）、粒をそろえ、最後に揺らす順。グラニュラーは最後に足すが、並ぶ位置の既定が
    /// 0（`ord_grain`）なので先頭にかかる。
    ///
    /// どの枠も MML から位置を変えられる（`%ord_tdrive` など。[`FxChain::order_by`]）。歪みの前の
    /// EQ は歪みと同じ位置（`ord_tdrive`）を読み、歪みの直前に付いて動く。
    pub(crate) fn standard(sample_rate: u32) -> Self {
        use crate::mixer::param;
        Self::new()
            .eq_pre()
            .order_by(param::ORD_TDRIVE)
            .fold()
            .order_by(param::ORD_FOLD)
            .drive()
            .order_by(param::ORD_TDRIVE)
            .crusher()
            .order_by(param::ORD_CRUSH)
            .eq()
            .order_by(param::ORD_EQ)
            .transient()
            .order_by(param::ORD_TS)
            .comp()
            .order_by(param::ORD_COMP)
            .mbc()
            .order_by(param::ORD_MBC)
            .phaser()
            .order_by(param::ORD_PHASER)
            .flanger(sample_rate)
            .order_by(param::ORD_FLANGER)
            .comb(sample_rate)
            .order_by(param::ORD_COMB)
            .granular(sample_rate)
            .order_by(param::ORD_GRAIN)
            .harmonizer(sample_rate)
            .order_by(param::ORD_HARM)
            .rotary(sample_rate)
            .order_by(param::ORD_ROT)
            .tstop()
            .order_by(param::ORD_TSTOP)
            .tape(sample_rate)
            .order_by(param::ORD_TAPE)
            .gate()
            .order_by(param::ORD_GATE)
            .deess()
            .order_by(param::ORD_DEESS)
            .exciter()
            .order_by(param::ORD_EXC)
            .fshift()
            .order_by(param::ORD_FSHIFT)
            .imager()
            .order_by(param::ORD_IMG)
            .stutter()
            .order_by(param::ORD_STUT)
    }

    /// マスターの既定のチェーン（重低音 → クラックル → サチュレーション → マルチバンドコンプ）。
    /// 低音を足してから歪ませ（足した低音にも倍音が乗って小さいスピーカーでも聞こえる）、
    /// 帯域ごとに音量をならす。最後のリミッターはチェーンに入れず、使う側（トラックのミキサー・
    /// ゲーム全体のミキサー）が `crate::mixer::limiter::Limiter` で掛ける（掛けるかを選べるように）。
    pub(crate) fn master(sample_rate: u32) -> Self {
        Self::new()
            .bass_boost(sample_rate)
            .crackle()
            .saturate()
            .mbc_master()
    }

    /// トラック単位の歪みを足す（[`DriveFx`]）。
    pub(crate) fn drive(self) -> Self {
        self.push(FxSlot::Drive(DriveFx::new()))
    }

    /// ウェーブフォルダーを足す（[`FoldFx`]）。
    pub(crate) fn fold(self) -> Self {
        self.push(FxSlot::Fold(FoldFx::new()))
    }

    /// ノイズゲートを足す（[`GateFx`]）。
    pub(crate) fn gate(self) -> Self {
        self.push(FxSlot::Gate(GateFx::new()))
    }

    /// ディエッサーを足す（[`DeessFx`]）。
    pub(crate) fn deess(self) -> Self {
        self.push(FxSlot::Deess(DeessFx::new()))
    }

    /// エキサイターを足す（[`ExciterFx`]）。
    pub(crate) fn exciter(self) -> Self {
        self.push(FxSlot::Exciter(ExciterFx::new()))
    }

    /// ステレオイメージャーを足す（[`ImagerFx`]）。
    pub(crate) fn imager(self) -> Self {
        self.push(FxSlot::Imager(ImagerFx::new()))
    }

    /// スタッターを足す（[`StutterFx`]。バッファは、使うと知らされたときに [`FxChain::prepare`] で作る）。
    pub(crate) fn stutter(self) -> Self {
        self.push(FxSlot::Stutter(StutterFx::lazy()))
    }

    /// 周波数シフターを足す（[`FshiftFx`]）。
    pub(crate) fn fshift(self) -> Self {
        self.push(FxSlot::Fshift(FshiftFx::new()))
    }

    /// トランジェントシェイパーを足す（[`TransientFx`]）。
    pub(crate) fn transient(self) -> Self {
        self.push(FxSlot::Transient(TransientFx::new()))
    }

    /// コムフィルターを足す（[`CombFx`]。遅延線をここで確保する）。
    pub(crate) fn comb(self, sample_rate: u32) -> Self {
        self.push(FxSlot::Comb(CombFx::new(sample_rate)))
    }

    /// ロータリーを足す（[`RotaryFx`]。遅延線をここで確保する）。
    pub(crate) fn rotary(self, sample_rate: u32) -> Self {
        self.push(FxSlot::Rotary(RotaryFx::new(sample_rate)))
    }

    /// ビットクラッシャーを足す（[`CrusherFx`]）。
    pub(crate) fn crusher(self) -> Self {
        self.push(FxSlot::Crusher(CrusherFx::new()))
    }

    /// 4 バンドの EQ のうち、歪みの後のバンド（`eqN_pre` = 0）を受け持つ段を足す（[`EqFx::post`]）。
    pub(crate) fn eq(self) -> Self {
        self.push(FxSlot::Eq(EqFx::post()))
    }

    /// 4 バンドの EQ のうち、歪みの前のバンド（`eqN_pre` = 1）を受け持つ段を足す（[`EqFx::pre`]）。
    pub(crate) fn eq_pre(self) -> Self {
        self.push(FxSlot::Eq(EqFx::pre()))
    }

    /// コンプレッサーを足す（[`CompFx`]）。
    pub(crate) fn comp(self) -> Self {
        self.push(FxSlot::Comp(CompFx::new()))
    }

    /// トラック用のマルチバンドコンプを足す（[`MbcFx::track`]）。
    pub(crate) fn mbc(self) -> Self {
        self.push(FxSlot::Mbc(MbcFx::track()))
    }

    /// マスター用のマルチバンドコンプを足す（[`MbcFx::master`]）。
    pub(crate) fn mbc_master(self) -> Self {
        self.push(FxSlot::Mbc(MbcFx::master()))
    }

    /// フェイザーを足す（[`PhaserFx`]）。
    pub(crate) fn phaser(self) -> Self {
        self.push(FxSlot::Phaser(PhaserFx::new()))
    }

    /// フランジャーを足す（[`FlangerFx`]。遅延線をここで確保する）。
    pub(crate) fn flanger(self, sample_rate: u32) -> Self {
        self.push(FxSlot::Flanger(FlangerFx::new(sample_rate)))
    }

    /// グラニュラーを足す（[`GranularFx`]。録るバッファは、使うと知らされたときに
    /// [`FxChain::prepare`] で作る）。
    pub(crate) fn granular(self, sample_rate: u32) -> Self {
        self.push(FxSlot::Granular(GranularFx::lazy(sample_rate)))
    }

    /// ハーモナイザーを足す（[`HarmonizerFx`]。遅延線をここで確保する）。
    pub(crate) fn harmonizer(self, sample_rate: u32) -> Self {
        self.push(FxSlot::Harmonizer(HarmonizerFx::new(sample_rate)))
    }

    /// テープ風の揺れと飽和を足す（[`TapeFx`]。遅延線をここで確保する）。
    pub(crate) fn tape(self, sample_rate: u32) -> Self {
        self.push(FxSlot::Tape(TapeFx::new(sample_rate)))
    }

    /// テープストップを足す（[`TstopFx`]。遅延線は、使うと知らされたときに [`FxChain::prepare`] で作る）。
    pub(crate) fn tstop(self) -> Self {
        self.push(FxSlot::Tstop(TstopFx::lazy()))
    }

    /// レコードのクラックルを足す（[`CrackleFx`]。マスター用）。
    pub(crate) fn crackle(self) -> Self {
        self.push(FxSlot::Crackle(CrackleFx::new()))
    }

    /// 重低音の持ち上げを足す（[`BassBoostFx`]）。
    pub(crate) fn bass_boost(self, sample_rate: u32) -> Self {
        self.push(FxSlot::BassBoost(BassBoostFx::new(sample_rate)))
    }

    /// サチュレーションを足す（[`SaturateFx`]）。
    pub(crate) fn saturate(self) -> Self {
        self.push(FxSlot::Saturate(SaturateFx::new()))
    }

    /// 直前に足した枠の「並ぶ位置」を、パラメータ `id` の値で決めるようにする（MML から順番を
    /// 変える口）。値が小さい枠ほど先にかかり、同じ値なら並べた順。
    ///
    /// 位置を持つチェーンでは、どの枠にも `order_by` を付ける（付けていない枠は位置 0 として
    /// 先頭に寄る）。空のチェーンに付けたらパニックする（作るときの誤り）。
    pub(crate) fn order_by(mut self, id: impl Into<u16>) -> Self {
        assert!(
            self.len > 0,
            "FxChain::order_by はエフェクトを足した後に呼ぶ"
        );
        self.order[self.len - 1] = Some(id.into());
        self.ordered = true;
        self
    }

    /// 空いている枠の先頭に入れる。[`MAX_FX`] を超えたらパニックする（作るときの誤り）。
    fn push(mut self, slot: FxSlot) -> Self {
        assert!(
            self.len < MAX_FX,
            "FxChain に MAX_FX より多くのエフェクトを並べた"
        );
        self.slots[self.len] = Some(slot);
        self.len += 1;
        self
    }

    /// 枠 `i` の順番の値。位置（パラメータの値、0〜9）を上の桁、並べた順を下の桁にするので、
    /// 同じ位置なら並べた順になり、値がすべて違う（並べ替えの結果が 1 つに決まる）。
    fn sort_key(&self, p: &Params<'_>, i: usize) -> u32 {
        let pos = self.order[i].map_or(0, |id| p.raw(id));
        pos * MAX_FX as u32 + i as u32
    }

    /// 位置のパラメータが変わっていたら、かける順を並べ直す。毎サンプル呼ぶが、並べ直すのは
    /// 値が変わったときだけ（[`MAX_FX`] 個以下の挿入ソート。メモリは確保しない）。
    fn reorder(&mut self, p: &Params<'_>) {
        let mut keys = [u32::MAX; MAX_FX];
        for (i, k) in keys.iter_mut().enumerate().take(self.len) {
            *k = self.sort_key(p, i);
        }
        if keys == self.keys {
            return;
        }
        self.keys = keys;
        for (i, slot) in self.perm.iter_mut().enumerate() {
            *slot = i as u8;
        }
        for i in 1..self.len {
            let mut j = i;
            while j > 0 && keys[self.perm[j - 1] as usize] > keys[self.perm[j] as usize] {
                self.perm.swap(j - 1, j);
                j -= 1;
            }
        }
    }

    /// 並べた順（位置を持つチェーンでは位置の順）にかける。使っていないエフェクトは飛ばす。
    ///
    /// 順番を変えても各エフェクトの状態（遅延線・フィルター）はそのまま持ち越す（並べ替えた瞬間に
    /// 音がとぎれないように）。
    pub(crate) fn process(&mut self, p: &Params<'_>, x: [f32; 2], sample_rate: f32) -> [f32; 2] {
        // 入力が前と同じなら `update` と並べ直しを飛ばし、かける枠の一覧だけを回す
        let key = p.key(sample_rate);
        if key.is_some() && key == self.last_key {
            let mut y = x;
            for k in 0..self.run_n {
                if let Some(fx) = self.slots[self.run[k] as usize].as_mut() {
                    y = fx.process(y, sample_rate);
                }
            }
            return y;
        }
        self.last_key = None;
        self.run_n = 0;
        let mut y = x;
        if !self.ordered {
            for (i, slot) in self.slots.iter_mut().enumerate() {
                let Some(fx) = slot.as_mut() else { continue };
                if fx.update(p, sample_rate) {
                    self.run[self.run_n] = i as u8;
                    self.run_n += 1;
                    y = fx.process(y, sample_rate);
                }
            }
        } else {
            self.reorder(p);
            for k in 0..self.len {
                let i = self.perm[k] as usize;
                if let Some(fx) = self.slots[i].as_mut() {
                    if fx.update(p, sample_rate) {
                        self.run[self.run_n] = i as u8;
                        self.run_n += 1;
                        y = fx.process(y, sample_rate);
                    }
                }
            }
        }
        self.last_key = key;
        y
    }

    /// 値の世代が `gen` のまま揺れがなければ、どのエフェクトもかからない（入力をそのまま返し、状態も
    /// 変わらない）か。
    ///
    /// 何のためにあるか：ミキサーが、音のないトラックを飛ばしてよいかを決める
    /// （[`TrackMixer::can_sleep`](crate::mixer::TrackMixer::can_sleep)）。エフェクトは一度かけると量を 0 に
    /// 戻しても通し続ける（[`Effect::update`]）ので、余韻や位相を持つものが 1 つでもあれば `false` になる。
    /// まだ [`FxChain::process`] を呼んでいない・値が変わったあとも `false`（`update` を飛ばさないため）。
    pub(crate) fn is_bypassed(&self, gen: u32, sample_rate: f32) -> bool {
        self.run_n == 0
            && self
                .last_key
                .as_ref()
                .is_some_and(|k| k.is_steady(gen, sample_rate))
    }

    /// 鳴らす前に、このトラックでパラメータ `param` が `value` になることを全部の枠へ知らせる
    /// （[`Effect::prepare`]。大きなバッファを使う枠だけが作る）。確保するので、音を作る途中では呼ばない。
    pub(crate) fn prepare(&mut self, param: usize, value: u32, sample_rate: u32) {
        for fx in self.slots.iter_mut().flatten() {
            fx.prepare(param, value, sample_rate);
        }
        self.last_key = None;
    }

    /// 全部の枠の大きなバッファを今すぐ作る（[`Effect::prepare_all`]。知らせのない使い方のため）。
    pub(crate) fn prepare_all(&mut self, sample_rate: u32) {
        for fx in self.slots.iter_mut().flatten() {
            fx.prepare_all(sample_rate);
        }
        self.last_key = None;
    }

    /// 全部の枠の大きなバッファのバイト数（[`Effect::buffer_bytes`]）。
    pub(crate) fn buffer_bytes(&self) -> usize {
        self.slots
            .iter()
            .flatten()
            .map(|fx| fx.buffer_bytes())
            .sum()
    }

    /// すべてのエフェクトを作ったときの状態に戻す。
    pub(crate) fn clear(&mut self) {
        for fx in self.slots.iter_mut().flatten() {
            fx.clear();
        }
        // `clear` は「使っているか」も戻すので、次の呼びでは必ず `update` する
        self.last_key = None;
    }
}

/// チェーンが自分で読むパラメータ（エフェクトの順番 `ord_*` など）。チェーンの読み方は口で調べないので、使われないパラメータを見つけるテストのためだけに宣言する。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct FxChainReads;

impl crate::mixer::param::ReadsParams for FxChainReads {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(crate::mixer::param::ORD_TDRIVE),
        crate::mixer::param::id8(crate::mixer::param::ORD_CRUSH),
        crate::mixer::param::id8(crate::mixer::param::ORD_EQ),
        crate::mixer::param::id8(crate::mixer::param::ORD_COMP),
        crate::mixer::param::id8(crate::mixer::param::ORD_PHASER),
        crate::mixer::param::id8(crate::mixer::param::ORD_FLANGER),
        crate::mixer::param::id8(crate::mixer::param::ORD_GRAIN),
        crate::mixer::param::id8(crate::mixer::param::ORD_HARM),
        crate::mixer::param::id8(crate::mixer::param::ORD_MBC),
        crate::mixer::param::id8(crate::mixer::param::ORD_TAPE),
        crate::mixer::param::id8(crate::mixer::param::ORD_TSTOP),
        crate::mixer::param::id8(crate::mixer::param::ORD_ROT),
        crate::mixer::param::id8(crate::mixer::param::ORD_TS),
        crate::mixer::param::id8(crate::mixer::param::ORD_FOLD),
        crate::mixer::param::id8(crate::mixer::param::ORD_COMB),
        crate::mixer::param::id16(crate::mixer::param::ORD_GATE),
        crate::mixer::param::id16(crate::mixer::param::ORD_DEESS),
        crate::mixer::param::id16(crate::mixer::param::ORD_EXC),
        crate::mixer::param::id16(crate::mixer::param::ORD_IMG),
        crate::mixer::param::id16(crate::mixer::param::ORD_FSHIFT),
        crate::mixer::param::id16(crate::mixer::param::ORD_STUT),
    ];
}
