// Test-only HTTPS proxy. Cutting just the register connection leaves WebKit's worker active.
const fs = require('node:fs');
const http = require('node:http');
const https = require('node:https');
const { spawn } = require('node:child_process');

const port = 9443;
const origin = `https://localhost:${port}`;
const control = '/__fixture/register-link';
let blocked;
const server = https.createServer({
  cert: fs.readFileSync(process.env.MANBITNA_E2E_TLS_CERT),
  key: fs.readFileSync(process.env.MANBITNA_E2E_TLS_KEY),
}, (req, res) => {
  const path = req.url.split('?')[0];
  if (path === control && req.method === 'POST') {
    let raw = '';
    req.on('data', chunk => { raw += chunk; });
    req.on('end', () => {
      try {
        const { block } = JSON.parse(raw);
        if (block !== null && !/^\/s\/[a-z0-9-]+\/teacher\/sessions\/[a-f0-9-]+\/register$/.test(block)) {
          res.writeHead(400).end();
          return;
        }
        blocked = block;
        res.writeHead(204).end();
      } catch {
        res.writeHead(400).end();
      }
    });
    return;
  }
  if (blocked && (path === blocked || path === `${blocked}/sync`)) {
    req.socket.destroy();
    return;
  }
  const forward = http.request({
    hostname: 'host.docker.internal', port: 19493, path: req.url, method: req.method,
    headers: { ...req.headers, 'x-forwarded-proto': 'https' },
  }, upstream => {
    res.writeHead(upstream.statusCode, upstream.headers);
    upstream.pipe(res);
  });
  forward.on('error', () => res.writeHead(502).end());
  req.pipe(forward);
});

server.listen(port, 'localhost', () => {
  const child = spawn(process.execPath, [
    'node_modules/playwright/cli.js', 'test', '--config', 'tests/fixtures/attendance/webkit-https.config.ts',
    ...process.argv.slice(2),
  ], {
    stdio: 'inherit',
    env: { ...process.env, MANBITNA_E2E_REGISTER_LINK: `${origin}${control}` },
  });
  child.on('exit', status => {
    server.closeAllConnections();
    server.close(() => process.exit(status ?? 1));
  });
});
