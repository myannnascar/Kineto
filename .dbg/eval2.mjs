import CDP from "chrome-remote-interface";
const targets = await (await fetch("http://127.0.0.1:9222/json/list")).json();
const pages = targets.filter(t=>t.type==="page");
const page = pages[Number(process.argv[2]||0)];
const client = await CDP({ target: page.webSocketDebuggerUrl });
const { result, exceptionDetails } = await client.Runtime.evaluate({expression: process.argv[3], returnByValue:true, awaitPromise:true});
if (exceptionDetails) console.error("EXC:", exceptionDetails.exception?.description ?? exceptionDetails.text);
else console.log(JSON.stringify(result.value ?? null));
await client.close();
