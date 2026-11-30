const target = (await (await fetch('http://127.0.0.1:9223/json')).json()).find(t => t.type === 'page');
if (!target) throw new Error('no page target');
const ws = new WebSocket(target.webSocketDebuggerUrl);
let seq = 0; const pending = new Map();
ws.onmessage = e => { const m = JSON.parse(e.data); if (m.id && pending.has(m.id)) { const {resolve,reject}=pending.get(m.id); pending.delete(m.id); m.error ? reject(new Error(JSON.stringify(m.error))) : resolve(m.result); } };
await new Promise((res,rej) => { ws.onopen=res; ws.onerror=rej; });
const send = (method, params={}) => new Promise((resolve,reject) => { const id=++seq; pending.set(id,{resolve,reject}); ws.send(JSON.stringify({id,method,params})); });
const expr = Buffer.from(process.argv[2], 'base64').toString('utf8');
const out = await send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
if (out.exceptionDetails) { console.error(JSON.stringify(out.exceptionDetails)); process.exitCode = 1; } else { console.log(JSON.stringify(out.result.value, null, 2)); }
if (process.argv[3]) { const shot = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false }); const { writeFile } = await import('node:fs/promises'); await writeFile(process.argv[3], Buffer.from(shot.data, 'base64')); console.log('SHOT ' + process.argv[3]); }
ws.close();