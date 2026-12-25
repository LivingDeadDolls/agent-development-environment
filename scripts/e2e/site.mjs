// ブラウザーの試験で開く、小さなサイト。CLI の終わりを待つ間は、試験のスレッドが止まる（execFileSync）ので、別のスレッドで答える。
import { createServer } from 'node:http';
import { parentPort, Worker, workerData } from 'node:worker_threads';

if (workerData?.pages) {
  const server = createServer((request, response) => {
    const body = workerData.pages[new URL(request.url, 'http://localhost').pathname];
    response.writeHead(body === undefined ? 404 : 200, { 'content-type': 'text/html; charset=utf-8' }).end(body);
  });
  server.listen(0, '127.0.0.1', () => parentPort.postMessage(server.address().port));
}

/** pages は、パス → HTML。url(パス) で、開く URL。 */
export async function serve(pages) {
  const site = new Worker(new URL(import.meta.url), { workerData: { pages } });
  const port = await new Promise((done, failed) => site.once('message', done).once('error', failed));
  // 試験が途中で落ちて閉じられなくても、試験のプロセスを引き止めない（通しの試験は 1 つずつなので、終わらないと全員が止まる）
  site.unref();
  return { url: (path) => `http://localhost:${port}${path}`, close: () => site.terminate() };
}
