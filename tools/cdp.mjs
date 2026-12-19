// Shared helpers for driving the running app over the WebView2 debugging port.
import fs from "node:fs";
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function connect(shots) {
  let url;
  for (let i = 0; i < 240 && !url; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${process.env.PORT || 9333}/json/list`)).json();
      url = list.find((t) => t.type === "page" && /localhost/.test(t.url))?.webSocketDebuggerUrl;
    } catch {}
    if (!url) await sleep(500);
  }
  if (!url) throw new Error("the app did not open a debugging port");
  const ws = new WebSocket(url);
  await new Promise((r) => ws.addEventListener("open", r));
  let id = 0;
  const waiting = new Map();
  const problems = [];
  ws.addEventListener("message", (e) => {
    const m = JSON.parse(e.data);
    if (m.id) waiting.get(m.id)?.(m);
    if (m.method === "Runtime.exceptionThrown") problems.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
    if (m.method === "Runtime.consoleAPICalled" && m.params.type === "error") problems.push(m.params.args.map((a) => a.value ?? a.description).join(" "));
  });
  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const n = ++id;
    waiting.set(n, (m) => (m.error ? reject(new Error(method + ": " + m.error.message)) : resolve(m.result)));
    ws.send(JSON.stringify({ id: n, method, params }));
  });
  await send("Runtime.enable");
  await send("DOM.enable");
  const js = async (expression) => {
    const r = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? expression);
    return r.result.value;
  };
  const main = "document.querySelector('main.work > section:not([hidden])')";
  const shot = async (name) => fs.writeFileSync(`${shots}/${name}.png`, Buffer.from((await send("Page.captureScreenshot", { format: "png" })).data, "base64"));
  async function until(expression, label, seconds = 60) {
    const start = Date.now();
    while (!(await js(`!!(${expression})`))) {
      if (Date.now() - start > seconds * 1000) { await shot("failed").catch(() => {}); throw new Error("timed out waiting for " + label); }
      await sleep(100);
    }
    return ((Date.now() - start) / 1000).toFixed(1);
  }
  const mouse = (type, x, y) => send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons: type === "mouseReleased" ? 0 : 1, clickCount: 1 });
  const clickAt = async (x, y) => { await mouse("mousePressed", x, y); await mouse("mouseReleased", x, y); await sleep(60); };
  async function click(text, scope = main) {
    const box = await js(`(() => {
      const b = [...${scope}.querySelectorAll('button')].find((b) => b.offsetParent && !b.disabled && b.textContent.trim().startsWith(${JSON.stringify(text)}));
      if (!b) return null; b.scrollIntoView({block: 'center'}); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2];
    })()`);
    if (!box) throw new Error("no button " + text);
    await clickAt(...box);
  }
  const KEYS = { ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40, Enter: 13, Home: 36, End: 35, Escape: 27, Tab: 9 };
  const key = async (k) => {
    const vk = KEYS[k] ?? k.toUpperCase().charCodeAt(0);
    await send("Input.dispatchKeyEvent", { type: "keyDown", key: k, code: k, windowsVirtualKeyCode: vk, text: k.length === 1 ? k : k === "Enter" ? "\r" : undefined });
    await send("Input.dispatchKeyEvent", { type: "keyUp", key: k, code: k, windowsVirtualKeyCode: vk });
    await sleep(60);
  };
  async function setFile(path) {
    const { root } = await send("DOM.getDocument", { depth: -1, pierce: true });
    const { nodeId } = await send("DOM.querySelector", { nodeId: root.nodeId, selector: "main.work > section:not([hidden]) input[type=file]" });
    await send("DOM.setFileInputFiles", { nodeId, files: [path] });
  }
  // by position, so it works in any language
  const ORDER = ["Explorer", "Database", "My games", "Train", "Settings"];
  const nav = (name) => js(`document.querySelectorAll('.side .navbtn')[${ORDER.indexOf(name)}].click()`);
  return { send, js, main, shot, until, mouse, clickAt, click, key, setFile, nav, problems };
}
