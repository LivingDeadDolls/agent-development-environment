// ブラウザーの試験で開く、小さなサイト。
import { createServer } from 'node:http';

/** pages は、パス → HTML。url(パス) で、開く URL。 */
export async function serve(pages) {
  const server = createServer((request, response) => {
    const body = pages[new URL(request.url, 'http://localhost').pathname];
    response.writeHead(body === undefined ? 404 : 200, { 'content-type': 'text/html; charset=utf-8' }).end(body);
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  const { port } = server.address();
  return { url: (path) => `http://localhost:${port}${path}`, close: () => new Promise((done) => (server.close(done), server.closeAllConnections())) };
}
