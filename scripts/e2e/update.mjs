// 更新の配布先のふり。試験用の .app を写して版の番号だけを変えたものを、新しい版として配る。鍵と場所は scripts/verify.sh が決める。
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { basename, join } from 'node:path';
import { bundle, root, work } from './app.mjs';

const run = (command, ...args) => execFileSync(command, args, { encoding: 'utf8', stdio: 'pipe', env: { ...process.env, COPYFILE_DISABLE: '1' } });

/** 置いてある .app の、版の番号。 */
export const installed = () => run('plutil', '-extract', 'CFBundleShortVersionString', 'raw', join(bundle(), 'Contents/Info.plist')).trim();

/** 署名が崩れていなければ通る。返すのは、端末ホストに付いている権限。 */
export function signed() {
  run('codesign', '--verify', '--deep', '--strict', bundle());
  return run('codesign', '-d', '--entitlements', '-', join(bundle(), 'Contents/MacOS/terminal-host'));
}

/** 配り始める。返したものの latest（今出ている版）と fault（ダウンロードで起こす失敗: cut・altered・stuck）は、途中で変えられる。 */
export async function distribute(version) {
  const folder = join(work, 'newer');
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  const app = join(folder, basename(bundle()));
  run('cp', '-cR', bundle(), app);
  run('plutil', '-replace', 'CFBundleShortVersionString', '-string', version, join(app, 'Contents/Info.plist'));
  // 端末ホストも、今のものとは違うものにする（名前を変えて署名すると、中身が変わる）。署名は、中のものから順に
  const sign = ['--force', '--sign', '-', '--options', 'runtime', '--entitlements', join(root, 'apps/desktop/entitlements.plist')];
  run('codesign', ...sign, '--identifier', 'newer', join(app, 'Contents/MacOS/terminal-host'));
  run('codesign', ...sign, app);
  const archive = `${app}.tar.gz`;
  run('tar', '-czf', archive, '-C', folder, basename(app));
  run(join(root, 'ui/node_modules/.bin/tauri'), 'signer', 'sign', '-f', join(work, 'update.key'), '-p', '', '--app-version', version, archive);
  const [file, signature] = [readFileSync(archive), readFileSync(`${archive}.sig`, 'utf8')];

  const endpoint = new URL(JSON.parse(readFileSync(join(work, 'app.json'), 'utf8')).plugins.updater.endpoints[0]);
  const shop = { latest: version, fault: null, close: () => (server.closeAllConnections(), server.close()) };
  const server = createServer((request, response) => {
    if (request.url === endpoint.pathname) {
      const platforms = { [`darwin-${process.arch === 'arm64' ? 'aarch64' : 'x86_64'}`]: { signature, url: `${endpoint.origin}/app` } };
      return response.end(JSON.stringify({ version: shop.latest, platforms }));
    }
    response.writeHead(200, { 'content-length': file.length });
    const half = file.subarray(0, file.length / 2);
    if (shop.fault === 'altered') return response.end(Buffer.concat([half, Buffer.alloc(file.length - half.length)]));
    if (!shop.fault) return response.end(file);
    response.write(half, () => shop.fault === 'cut' && response.destroy());
  });
  await new Promise((done, failed) => server.listen(endpoint.port, endpoint.hostname, done).on('error', failed));
  return shop;
}
