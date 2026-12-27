import { dirname } from 'node:path';
import { after } from 'node:test';
import { createServer } from 'vite';

/** 同時に動く試験どうしでキャッシュを分ける。 */
export async function testServer(name) {
  const vite = await createServer({ root: dirname(import.meta.dirname), cacheDir: `node_modules/.vite-${name}-test`, server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
  after(() => vite.close());
  return vite;
}
