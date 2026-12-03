//! 作った表のキャッシュ（中身のハッシュで覚え、曲を作り直しても同じ WAV なら作り直さない）と、
//! 音源を作るときにスロットへ並べる口。

use super::*;

/// 作った表を覚えておく数（使っていない時間の長いものから捨てる）。
pub(super) const CACHE_LEN: usize = 16;

/// 覚えておく表のメモリの合計の上限（バイト）。`morph=8` の表は 1 つで数十 MB になるので、数だけで
/// なく大きさでも制限する（1 曲の上限の 2 倍＝今の曲と、直前に書き直した曲の分）。鳴っている曲の表は
/// `Arc` で音源が持っているので、ここから外しても消えない。
pub(super) const CACHE_BYTES: usize = 2 * crate::synth::WAVETABLE_MEMORY_LIMIT;

/// 取り込みの設定ごとに作った表（プロセスで共有）。曲を作り直しても同じ WAV なら作り直さない。
static CACHE: Mutex<Vec<(u64, Arc<ImportedTable>)>> = Mutex::new(Vec::new());

/// 中身と取り込みの設定のハッシュ。
pub(super) fn key(a: &WavetableAsset) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    match &a.source {
        WavetableSource::Wav {
            data,
            frame,
            morph,
            extract,
            ..
        } => {
            0u8.hash(&mut h);
            data.hash(&mut h);
            frame.hash(&mut h);
            morph.hash(&mut h);
            extract.hash(&mut h);
        }
        WavetableSource::Waves { waves, lofi, .. } => {
            1u8.hash(&mut h);
            waves.hash(&mut h);
            lofi.hash(&mut h);
        }
    }
    a.norm.hash(&mut h);
    h.finish()
}

/// 表を作る（同じ中身と設定の表を作ったことがあれば、それを返す）。
pub(in crate::synth::va::engine) fn cached(
    a: &WavetableAsset,
) -> Result<Arc<ImportedTable>, ImportError> {
    let k = key(a);
    if let Ok(mut cache) = CACHE.lock() {
        if let Some(i) = cache.iter().position(|(c, _)| *c == k) {
            // 使ったものを最後へ（古いものから外す）
            let hit = cache.remove(i);
            let t = hit.1.clone();
            cache.push(hit);
            return Ok(t);
        }
    }
    let t = Arc::new(ImportedTable::build(a)?);
    if let Ok(mut cache) = CACHE.lock() {
        cache.push((k, t.clone()));
        let total =
            |c: &Vec<(u64, Arc<ImportedTable>)>| c.iter().map(|(_, t)| t.bytes()).sum::<usize>();
        while cache.len() > 1 && (cache.len() > CACHE_LEN || total(&cache) > CACHE_BYTES) {
            cache.remove(0);
        }
    }
    Ok(t)
}

/// 曲の `#wavetable` からスロットの表を作る（音源を作るとき）。表にできない WAV と、合計のメモリが
/// 上限を超える分は空のまま（診断は翻訳のときに出ている）。
pub(in crate::synth::va::engine) fn load_slots(assets: &[WavetableAsset]) -> Slots {
    let mut slots: Slots = Default::default();
    let mut used = 0usize;
    for a in assets {
        if let Ok(t) = cached(a) {
            if used + t.bytes() > crate::synth::WAVETABLE_MEMORY_LIMIT {
                continue;
            }
            used += t.bytes();
            if let Some(s) = slots.get_mut(a.slot as usize) {
                *s = Some(t);
            }
        }
    }
    slots
}
