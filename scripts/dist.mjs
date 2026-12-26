// 配るもの（.dmg と、更新用のファイル）を target/dist に作る: mise run dist 1.2.3
// 更新用の鍵か、Apple の証明書が無ければ、その分を抜いて作る。用意するものは RELEASE.md
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, globSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { releaseUrl } from './release-url.mjs';

const root = join(import.meta.dirname, '..');
const out = join(root, 'target/dist');
// mise run build の .app は、使っている最中かもしれないので、別の所に作る
const build = join(root, 'target/dist-build');
const PUBLIC_KEY = 'apps/desktop/update.pub';

function fail(why) {
  console.error(why);
  process.exit(1);
}
const [version = ''] = process.argv.slice(2);
if (!/^\d+\.\d+\.\d+$/.test(version)) fail('版を渡す: mise run dist 1.2.3');

// GitHub Actions は、登録していない Secrets を空の文字で渡す。残すと、Tauri は証明書があるとみなして失敗する
const env = Object.fromEntries(Object.entries(process.env).filter(([, value]) => value));
// 決めないと、設定にある仮の署名の名義（-）と証明書が合わずに失敗する。名前の一部でよい
if (env.APPLE_CERTIFICATE) env.APPLE_SIGNING_IDENTITY ??= 'Developer ID Application';
const run = (command, args, options) => execFileSync(command, args, { cwd: root, env, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], ...options });

const pubkey = existsSync(join(root, PUBLIC_KEY)) ? readFileSync(join(root, PUBLIC_KEY), 'utf8').trim() : null;
const updates = pubkey && env.TAURI_SIGNING_PRIVATE_KEY;
// 片方だけあるのは、登録の漏れ。気づかずに配ると、入れた人に次の版を届けられない
if (!updates && env.GITHUB_ACTIONS && (pubkey || env.TAURI_SIGNING_PRIVATE_KEY)) fail(`更新用の鍵の片方が無い: ${pubkey ? 'Secrets の TAURI_SIGNING_PRIVATE_KEY' : PUBLIC_KEY}`);
if (!updates) console.warn(`更新用の鍵（${PUBLIC_KEY} と TAURI_SIGNING_PRIVATE_KEY）が無いので、更新を確認しないアプリを作る。入れた人に、次の版は届かない`);
if (!env.APPLE_SIGNING_IDENTITY) console.warn('Apple の証明書が無いので、仮の署名で作る。開くときに、macOS の警告が出る');

// 更新を配るときだけ、Actions では実行中のリポジトリ、手元では origin を使う
const repository = updates && releaseUrl(env.GITHUB_REPOSITORY
  ? `${env.GITHUB_SERVER_URL}/${env.GITHUB_REPOSITORY}`
  : run('git', ['remote', 'get-url', 'origin']));
if (updates && !repository) fail('更新の配布先を決められません。リポジトリの URL を確認してください');

const config = {
  version,
  ...(updates && {
    bundle: { createUpdaterArtifacts: true },
    // requireSignedVersion: latest.json だけを書き換えて、古い版を新しい版に見せることができないように
    plugins: { updater: { pubkey, endpoints: [`${repository}/releases/latest/download/latest.json`], requireSignedVersion: true } },
  }),
};
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
// CI: 付けないと、.dmg の窓を整えるために Finder を操作する
run('mise', ['run', 'build', '--bundles', 'app,dmg', '--config', JSON.stringify(config)], { env: { ...env, CI: 'true', CARGO_TARGET_DIR: build }, stdio: 'inherit' });

const bundle = join(build, 'release/bundle');
const [app] = globSync(join(bundle, 'macos/*.app'));
// GitHub は、ファイル名の空白を書き換える
const name = basename(app, '.app').replaceAll(' ', '-');
const arch = process.arch === 'arm64' ? 'aarch64' : 'x86_64';
copyFileSync(join(bundle, 'dmg', `${basename(app, '.app')}_${version}_${arch === 'aarch64' ? arch : 'x64'}.dmg`), join(out, `${name}_${version}_${arch}.dmg`));

if (updates) {
  /** 鍵の番号。公開鍵と署名の、どちらにも入っている。 */
  const keyOf = (text) => Buffer.from(Buffer.from(text, 'base64').toString().split('\n')[1], 'base64').toString('hex', 2, 10);
  const signature = readFileSync(`${app}.tar.gz.sig`, 'utf8');
  if (keyOf(signature) !== keyOf(pubkey)) fail(`TAURI_SIGNING_PRIVATE_KEY が、${PUBLIC_KEY} と組になっていない。配ると、入れた人に次の版が届かなくなる`);
  const archive = `${name}_${version}_${arch}.app.tar.gz`;
  copyFileSync(`${app}.tar.gz`, join(out, archive));
  const platforms = { [`darwin-${arch}`]: { signature, url: `${repository}/releases/download/v${version}/${archive}` } };
  writeFileSync(join(out, 'latest.json'), `${JSON.stringify({ version, pub_date: new Date().toISOString(), platforms }, null, 2)}\n`);
}
console.log(`できたもの: ${out}\n${run('ls', ['-l', out])}`);
