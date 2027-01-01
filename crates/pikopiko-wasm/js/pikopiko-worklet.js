// pikopiko-wasm を AudioWorklet で鳴らす例（Chrome 158・Firefox 155・Safari の WebKit 26.6 で音が出ることを確かめた）。
//
// 組み立て：wasm-pack build crates/pikopiko-wasm --target web --out-dir pkg
// （または cargo build --target wasm32-unknown-unknown のあと wasm-bindgen --target web --out-dir pkg）。
// このファイルと pikopiko-text-shim.js を pkg/ と同じ場所に置く（置き場所を変えたら下の import の道を直す）。
//
// 使い方（メインスレッド）：
//   const module = await WebAssembly.compileStreaming(fetch("pkg/pikopiko_wasm_bg.wasm"));
//   const ctx = new AudioContext();
//   await ctx.audioWorklet.addModule("pikopiko-worklet.js");
//   const node = new AudioWorkletNode(ctx, "pikopiko", { outputChannelCount: [2] });
//   node.connect(ctx.destination);
//   node.port.postMessage({ type: "init", module });
//   node.port.postMessage({ type: "load", mml: "A t120 o4 l4 c d e f", options: '{"lang":"ja"}' });
//   node.port.postMessage({ type: "command", name: "play", a: 0, b: 0 });
//   // ブラウザは利用者の操作（クリックなど）のあとでないと音を出さない。その中で ctx.resume() を呼ぶ。
//
// メッセージ（メインスレッド → worklet）：init / load / command / notify
// メッセージ（worklet → メインスレッド）：ready / diagnostics（JSON の文字列）/ notice（JSON の文字列）/ error
//
// worklet の約束：
// - 動的な import() は使えない（WorkletGlobalScope では禁じられている）ので、glue は静的に import する。
// - TextDecoder・TextEncoder がないので、glue より先に pikopiko-text-shim.js を import する（順番が大事）。
// - fetch もないので、wasm はメインスレッドで WebAssembly.Module にしてから送り、initSync で開く。

import "./pikopiko-text-shim.js";
import { initSync, compile } from "./pkg/pikopiko_wasm.js";

let player = null;

class PikopikoProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.ready = false;
    this.port.onmessage = (e) => {
      const m = e.data;
      try {
        if (m.type === "init") {
          initSync({ module: m.module });
          this.ready = true;
          this.port.postMessage({ type: "ready" });
        } else if (m.type === "load" && this.ready) {
          const out = compile(m.mml, m.options || "");
          this.port.postMessage({ type: "diagnostics", json: out.diagnostics });
          if (out.ok) {
            const song = out.takeSong();
            player = song.createPlayer(sampleRate); // sampleRate は worklet のグローバル
            player.notify("marker,finished,loop");
          }
        } else if (m.type === "command" && player) {
          player.command(m.name, m.a || 0, m.b || 0);
        } else if (m.type === "notify" && player) {
          player.notify(m.names);
        }
      } catch (err) {
        this.port.postMessage({ type: "error", message: String(err) });
      }
    };
  }

  process(_inputs, outputs) {
    const out = outputs[0];
    if (player && out.length >= 2) {
      player.render(out[0], out[1]); // 128 フレームずつ
      let n;
      while ((n = player.pollNotice()) !== undefined) {
        this.port.postMessage({ type: "notice", json: n });
      }
    }
    return true;
  }
}

registerProcessor("pikopiko", PikopikoProcessor);
