// Kineto 页面自检工具（通过 WebView2 CDP，无需人工截图）
// 用法:
//   node scripts/inspect.mjs shot [ outfile ]      截图页面（默认 .dbg/page.png）
//   node scripts/inspect.mjs eval "<js expr>"      在页面里执行 JS 并打印结果
//   node scripts/inspect.mjs console [seconds]     捕获控制台输出 N 秒
import CDP from "chrome-remote-interface";
import fs from "node:fs";

const mode = process.argv[2] || "shot";

const PORT = process.env.CDP_PORT || "9322";
const targets = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
// PAGE_INDEX picks among multiple windows (0 = main, 1 = player window, ...).
const pages = targets.filter((t) => t.type === "page");
const page = pages[Number(process.env.PAGE_INDEX || 0)];
if (!page) {
  console.error("未找到应用页面（app 是否在运行？dev 需带 WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9322）");
  process.exit(1);
}
const client = await CDP({ target: page.webSocketDebuggerUrl });

if (mode === "shot") {
  const out = process.argv[3] || ".dbg/page.png";
  fs.mkdirSync(".dbg", { recursive: true });
  const { data } = await client.Page.captureScreenshot({ format: "png" });
  fs.writeFileSync(out, Buffer.from(data, "base64"));
  console.log("saved:", out);
} else if (mode === "eval") {
  const expr = process.argv[3] || "document.title";
  const { result, exceptionDetails } = await client.Runtime.evaluate({
    expression: expr,
    returnByValue: true,
    awaitPromise: true,
  });
  if (exceptionDetails) console.error("EXC:", exceptionDetails.exception?.description ?? exceptionDetails.text);
  else console.log(JSON.stringify(result.value ?? null, null, 1));
} else if (mode === "console") {
  const secs = Number(process.argv[3] || 5);
  client.Runtime.consoleAPICalled(({ type, args }) =>
    console.log(`[console.${type}]`, args.map((a) => a.value ?? a.description ?? a.type).join(" ")),
  );
  client.Runtime.exceptionThrown(({ exceptionDetails }) =>
    console.log("[uncaught]", exceptionDetails.exception?.description ?? exceptionDetails.text),
  );
  await client.Runtime.enable();
  await new Promise((r) => setTimeout(r, secs * 1000));
}
await client.close();
