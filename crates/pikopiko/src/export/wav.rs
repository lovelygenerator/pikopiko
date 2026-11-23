//! 16bit PCM ステレオの WAV を書く（外部クレートなし）。
//!
//! CLI の `render` と MCP の `render_mml` が同じ形式で書き出すための共通部品。

use crate::compiler::song::SongMeta;

/// ステレオのサンプルを 16bit PCM の WAV（ヘッダー 44 バイト + データ）にする。
pub fn encode_pcm16(samples: &[[f32; 2]], sample_rate: u32) -> Vec<u8> {
    encode_pcm16_with_meta(samples, sample_rate, &SongMeta::default())
}

/// [`encode_pcm16`] に、曲の情報（`#title` など）を `LIST`／`INFO` の区画として足す。
/// 曲名は `INAM`、アーティスト（なければ作曲者）は `IART`、著作権は `ICOP`、コメントは `ICMT`。
/// 情報が 1 つもなければ [`encode_pcm16`] と同じバイト列になる。
pub fn encode_pcm16_with_meta(samples: &[[f32; 2]], sample_rate: u32, meta: &SongMeta) -> Vec<u8> {
    let info = info_chunk(meta);
    let data_len = samples.len() as u32 * 4;
    let mut b = Vec::with_capacity(44 + info.len() + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + info.len() as u32 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes()); // fmt チャンクの長さ
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&2u16.to_le_bytes()); // チャンネル数
    b.extend_from_slice(&sample_rate.to_le_bytes());
    b.extend_from_slice(&(sample_rate * 4).to_le_bytes()); // バイトレート
    b.extend_from_slice(&4u16.to_le_bytes()); // ブロック長
    b.extend_from_slice(&16u16.to_le_bytes()); // ビット数
    b.extend_from_slice(&info);
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for f in samples {
        for &s in f {
            let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
            b.extend_from_slice(&v.to_le_bytes());
        }
    }
    b
}

/// `LIST`／`INFO` の区画（情報がなければ空）。
fn info_chunk(meta: &SongMeta) -> Vec<u8> {
    let artist = meta.artist.as_ref().or(meta.composer.as_ref());
    let fields: [(&[u8; 4], Option<&String>); 4] = [
        (b"INAM", meta.title.as_ref()),
        (b"IART", artist),
        (b"ICOP", meta.copyright.as_ref()),
        (b"ICMT", meta.comment.as_ref()),
    ];
    let mut body = Vec::new();
    for (id, v) in fields {
        let Some(v) = v else { continue };
        // 文字列は UTF-8 で、終わりに 0 を置き、奇数の長さなら 1 バイト詰める
        let mut text = v.as_bytes().to_vec();
        text.push(0);
        body.extend_from_slice(id);
        body.extend_from_slice(&(text.len() as u32).to_le_bytes());
        let odd = text.len() % 2 == 1;
        body.extend_from_slice(&text);
        if odd {
            body.push(0);
        }
    }
    if body.is_empty() {
        return body;
    }
    let mut out = Vec::with_capacity(12 + body.len());
    out.extend_from_slice(b"LIST");
    out.extend_from_slice(&(4 + body.len() as u32).to_le_bytes());
    out.extend_from_slice(b"INFO");
    out.extend_from_slice(&body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_and_size() {
        let w = encode_pcm16(&[[0.0, 1.0], [-1.0, 0.5]], 44_100);
        assert_eq!(w.len(), 44 + 8);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()), 36 + 8);
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), 44_100);
        assert_eq!(i16::from_le_bytes([w[46], w[47]]), i16::MAX);
        assert_eq!(i16::from_le_bytes([w[48], w[49]]), -i16::MAX);
    }

    #[test]
    fn info_chunk_only_when_meta() {
        let s = [[0.0, 0.0]; 3];
        assert_eq!(
            encode_pcm16(&s, 8000),
            encode_pcm16_with_meta(&s, 8000, &SongMeta::default())
        );
        let meta = SongMeta {
            title: Some("Stage 1".into()),
            composer: Some("me".into()),
            ..Default::default()
        };
        let w = encode_pcm16_with_meta(&s, 8000, &meta);
        let riff = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
        assert_eq!(riff + 8, w.len());
        let list = &w[36..];
        assert_eq!(&list[0..4], b"LIST");
        let len = u32::from_le_bytes(list[4..8].try_into().unwrap()) as usize;
        assert_eq!(&list[8..12], b"INFO");
        // INAM "Stage 1\0"（8 バイト）、IART "me\0" + 詰め（4 バイト）
        assert_eq!(len, 4 + (8 + 8) + (8 + 4));
        assert_eq!(&list[12..16], b"INAM");
        assert_eq!(&list[20..28], b"Stage 1\0");
        assert_eq!(&list[28..32], b"IART");
        assert_eq!(&list[8 + len..8 + len + 4], b"data");
    }
}
