// ブラウザーの試験で開く、小さなサイト。
import { createServer } from 'node:http';

/** pages は、パス → HTML。url(パス) で、開く URL。 */
export async function serve(pages) {
  const server = createServer((request, response) => {
    const body = pages[new URL(request.url, 'http://localhost').pathname];
    response.writeHead(body === undefined ? 404 : 200, { 'content-type': 'text/html; charset=utf-8' }).end(body);
  });
  // 試験が途中で落ちて閉じられなくても、試験のプロセスを引き止めない（通しの試験は、1 つずつの順番待ちなので、終わらないと全員が止まる）
  server.unref().on('connection', (socket) => socket.unref());
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  const { port } = server.address();
  return { url: (path) => `http://localhost:${port}${path}`, close: () => new Promise((done) => (server.close(done), server.closeAllConnections())) };
}
