import { execFileSync } from 'node:child_process';
import { createServer, request } from 'node:http';
import { once } from 'node:events';

export async function serviceWorkerUpgradeProxy(target) {
  const earlier = execFileSync('git', ['show', 'c853c4b36ab877fe24d56dd6af62ab78921f85a0:apps/web/static/sw.js']);
  // Exercise the original v3 caching strategy using the current build's asset names.
  const previousShell = earlier.toString().replace(/\/pkg\/[a-z0-9_]+_web(?=\.|_bg\.)/g, '/pkg/newsystem_pos_web');
  const shellWithStorage = previousShell.replace("'/styles.css',", "'/styles.css', '/site/pos-storage.js',");
  let upgrade = false;
  const options = (req) => ({ method: req.method, headers: { ...req.headers, host: target.host } });
  const server = createServer((req, res) => {
    if (!upgrade && req.url === '/sw.js') {
      res.writeHead(200, { 'Content-Type': 'application/javascript', 'Cache-Control': 'no-store' });
      res.end(shellWithStorage);
      return;
    }
    const targetRequest = request(new URL(req.url, target), options(req), (upstream) => {
      res.writeHead(upstream.statusCode, upstream.headers);
      upstream.pipe(res);
    });
    targetRequest.on('error', () => res.writeHead(502).end());
    req.pipe(targetRequest);
  });
  const sockets = new Set();
  server.on('connection', (socket) => {
    sockets.add(socket);
    socket.on('error', () => socket.destroy());
    socket.on('close', () => sockets.delete(socket));
  });
  server.on('upgrade', (req, socket, head) => {
    const targetRequest = request(new URL(req.url, target), options(req));
    targetRequest.on('upgrade', (response, upstream, upstreamHead) => {
      const headers = [];
      for (let i = 0; i < response.rawHeaders.length; i += 2) {
        headers.push(response.rawHeaders[i] + ': ' + response.rawHeaders[i + 1]);
      }
      socket.write('HTTP/1.1 101 Switching Protocols\r\n' + headers.join('\r\n') + '\r\n\r\n');
      if (upstreamHead.length) socket.write(upstreamHead);
      if (head.length) upstream.write(head);
      socket.pipe(upstream).pipe(socket);
      socket.on('close', () => upstream.destroy());
      upstream.on('error', () => socket.destroy());
    });
    targetRequest.on('response', () => socket.destroy());
    targetRequest.on('error', () => socket.destroy());
    targetRequest.end();
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  return {
    origin: 'http://127.0.0.1:' + server.address().port,
    upgrade: () => { upgrade = true; },
    async close() {
      for (const socket of sockets) socket.destroy();
      await new Promise((resolve) => server.close(resolve));
    },
  };
}
