import { spawnSync } from 'node:child_process';
import { appendFileSync, cpSync, globSync, readFileSync, rmSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { importsOf } from './imports.mjs';

/**
 * dependency-cruiser は .svelte を JS に変換してから読むので、型だけの import が消えて検査をすり抜ける。
 * .svelte を import だけの .svelte.ts に置き換えた写しを作り、そちらを検査する（パスの規則はそのまま効く）。
 */
const ui = fileURLToPath(new URL('..', import.meta.url));
const copy = `${ui}node_modules/.cache/deps`;

rmSync(copy, { recursive: true, force: true });
cpSync(`${ui}src`, `${copy}/src`, { recursive: true });
cpSync(`${ui}tsconfig.json`, `${copy}/tsconfig.json`);
for (const file of globSync('src/**/*.svelte', { cwd: copy })) {
  // 同じ名前の .svelte.ts があれば（状態を分けたとき）、その後ろに足す
  appendFileSync(`${copy}/${file}.ts`, `\n${importsOf(readFileSync(`${copy}/${file}`, 'utf8'))}`);
  rmSync(`${copy}/${file}`);
}
const { status } = spawnSync(`${ui}node_modules/.bin/depcruise`, ['src', '--config', `${ui}.dependency-cruiser.cjs`], { cwd: copy, stdio: 'inherit' });
process.exitCode = status ?? 1;
