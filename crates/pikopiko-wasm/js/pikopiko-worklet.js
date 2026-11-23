// pikopiko-wasm を AudioWorklet で鳴らす例（まだブラウザでの動作は確かめていない）。
//
// 使い方（メインスレッド）：
//   const wasmBytes = await (await fetch("pikopiko_wasm_bg.wasm")).arrayBuffer();
//   const module = await WebAssembly.compile(wasmBytes);
//   const ctx = new AudioContext();
//   await ctx.audioWorklet.addModule("pikopiko-worklet.js");
//   const node = new AudioWorkletNode(ctx, "pikopiko", { outputChannelCount: [2] });
//   node.connect(ctx.destination);
//   // glue は wasm-pack build --target web --out-dir pkg で作る。AudioWorkletGlobalScope には
//   // TextDecoder・fetch がないので、この例は glue を worklet 側に取り込む（import）代わりに、
//   // 下の PikopikoProcessor が「messages」で受けたものだけを使う。
//   node.port.postMessage({ type: "init", module, glueUrl: "pkg/pikopiko_wasm.js" });
//   node.port.postMessage({ type: "load", mml: "A t120 o4 l4 c d e f", options: '{"lang":"ja"}' });
//   node.port.postMessage({ type: "command", name: "play", a: 0, b: 0 });
//
// メッセージ（メインスレッド → worklet）：init / load / command / notify
// メッセージ（worklet → メインスレッド）：diagnostics（JSON の文字列）/ notice（JSON の文字列）/ error
//
// 注意：worklet では動的な import() が使えない環境がある。その場合は glue を 1 つのファイルに
// まとめ（バンドラー）、TextDecoder の代わりになる小さな実装を先頭に足す。

let wasm = null; // glue のモジュール（compile・Song・Player）
let player = null;

class PikopikoProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.port.onmessage = async (e) => {
      const m = e.data;
      try {
        if (m.type === "init") {
          wasm = await import(m.glueUrl);
          wasm.initSync({ module: m.module });
        } else if (m.type === "load" && wasm) {
          const out = wasm.compile(m.mml, m.options || "");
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
