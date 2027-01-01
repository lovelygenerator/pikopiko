// AudioWorkletGlobalScope には TextDecoder・TextEncoder がない（Chrome と Firefox）。wasm-bindgen の glue は
// 読み込んだ時点でこの 2 つを作るので、glue より先にこのファイルを import して UTF-8 だけの小さな代わりを置く。
// ほかの場所（メインスレッド・Worker）では本物があるので何もしない。

if (typeof globalThis.TextDecoder === "undefined") {
  globalThis.TextDecoder = class TextDecoder {
    decode(input) {
      if (input === undefined) return "";
      const b = input instanceof Uint8Array ? input : new Uint8Array(input.buffer ?? input);
      let out = "";
      const codes = [];
      for (let i = 0; i < b.length; ) {
        const c = b[i];
        let cp;
        if (c < 0x80) {
          cp = c;
          i += 1;
        } else if (c < 0xe0) {
          cp = ((c & 0x1f) << 6) | (b[i + 1] & 0x3f);
          i += 2;
        } else if (c < 0xf0) {
          cp = ((c & 0x0f) << 12) | ((b[i + 1] & 0x3f) << 6) | (b[i + 2] & 0x3f);
          i += 3;
        } else {
          cp = ((c & 0x07) << 18) | ((b[i + 1] & 0x3f) << 12) | ((b[i + 2] & 0x3f) << 6) | (b[i + 3] & 0x3f);
          i += 4;
        }
        codes.push(cp);
        if (codes.length >= 4096) {
          out += String.fromCodePoint(...codes);
          codes.length = 0;
        }
      }
      return out + String.fromCodePoint(...codes);
    }
  };
}

if (typeof globalThis.TextEncoder === "undefined") {
  globalThis.TextEncoder = class TextEncoder {
    encode(s = "") {
      const out = [];
      for (const ch of s) {
        const cp = ch.codePointAt(0);
        if (cp < 0x80) out.push(cp);
        else if (cp < 0x800) out.push(0xc0 | (cp >> 6), 0x80 | (cp & 0x3f));
        else if (cp < 0x10000) out.push(0xe0 | (cp >> 12), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f));
        else
          out.push(
            0xf0 | (cp >> 18),
            0x80 | ((cp >> 12) & 0x3f),
            0x80 | ((cp >> 6) & 0x3f),
            0x80 | (cp & 0x3f),
          );
      }
      return new Uint8Array(out);
    }
  };
}
