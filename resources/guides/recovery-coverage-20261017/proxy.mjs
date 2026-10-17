import http from 'node:http';
import { readFileSync, writeFileSync, appendFileSync, existsSync } from 'node:fs';
import { resolve, join } from 'node:path';
const root = resolve(import.meta.dirname, '../../verification/recovery-coverage-20261017');
const controlFile = join(root, 'proxy-control.json'), traceFile = join(root, 'proxy-trace.jsonl');
if (!existsSync(controlFile)) writeFileSync(controlFile, JSON.stringify({ mode: 'pass' }));
const control = () => { try { return JSON.parse(readFileSync(controlFile)); } catch { return { mode: 'pass' }; } };
function log(value) { appendFileSync(traceFile, JSON.stringify({ at: new Date().toISOString(), ...value }) + '\n'); }
const server = http.createServer(async (request, response) => {
  const parts = []; let size = 0, disconnected = false;
  response.on('close', () => { if (!response.writableEnded) disconnected = true; });
  for await (const part of request) { size += part.length; if (size > 1048576) { response.writeHead(413).end(); return; } parts.push(part); }
  const body = Buffer.concat(parts), path = request.url;
  if(request.headers['x-tastegeo-edit-mode']==='recovery')writeFileSync(join(root,'last-recovery-request.json'),JSON.stringify({path,body:body.toString('utf8'),headers:Object.fromEntries(Object.entries(request.headers).filter(([name])=>name.startsWith('x-tastegeo-')))}));
  let step; try { step = JSON.parse(body).step; } catch { /* reads */ }
  const config = control();
  const recoveryMatch = control().recovery === true && request.headers['x-tastegeo-edit-mode'] === 'recovery' && request.headers['x-tastegeo-recovery-action'] === (config.action??'begin');
  const matches = request.method === 'POST' && path.startsWith('/rest/feature-edit-operations/') && (request.headers['x-tastegeo-edit-mode'] === 'execute' || recoveryMatch);
  const mode = matches ? config.mode : 'pass', key = matches ? path.split('/').at(-1) : undefined;
  const wait = async () => { while (!disconnected && control().token === config.token && control().mode === mode) await new Promise(ok => setTimeout(ok, 30)); };
  if (mode === 'hold-before') { log({ phase: 'before', key, step, token: config.token }); await wait(); if (disconnected) { log({ phase: 'cancelled-before', key }); return; } }
  try {
    const upstream = await fetch('http://127.0.0.1:6908' + path, { method: request.method, headers: { ...request.headers, host: '127.0.0.1:6908', connection: 'close' }, ...(body.length ? { body } : {}) });
    const bytes = Buffer.from(await upstream.arrayBuffer());
    if (matches) log({ phase: 'upstream', key, step, status: upstream.status, mode, token: config.token });
    if (mode === 'drop-after') { writeFileSync(controlFile, JSON.stringify({ mode: 'pass' })); response.destroy(); return; }
    if (mode === 'hold-after') { log({ phase: 'after', key, step, token: config.token }); await wait(); if (control().mode === 'drop-after') { writeFileSync(controlFile, JSON.stringify({mode:'pass'})); response.destroy(); return; } }
    if (disconnected) return;
    const headers = Object.fromEntries([...upstream.headers].filter(([key]) => !['transfer-encoding', 'connection', 'content-encoding', 'content-length'].includes(key)));
    response.writeHead(upstream.status, headers); response.end(bytes);
  } catch { log({ phase: 'unavailable', key, step }); if (!disconnected) response.writeHead(503).end('owned upstream unavailable'); }
});
server.listen(6909, '127.0.0.1', () => log({ phase: 'listening', port: 6909, pid: process.pid }));
