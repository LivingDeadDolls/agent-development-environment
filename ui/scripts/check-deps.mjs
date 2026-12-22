import { spawnSync } from 'node:child_process';
import { cpSync, globSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { importsOf, toComponents } from './imports.mjs';

/**
 * dependency-cruiser は .svelte を JS に変換してから読むので、型だけの import が消えて検査をすり抜ける。
 * .svelte を、import だけの .svelte-component.ts に置き換えた写しを作り、そちらを検査する（パスの規則はそのまま効く）。
 */
const ui = fileURLToPath(new URL('..', import.meta.url));
const copy = `${ui}node_modules/.cache/deps`;

rmSync(copy, { recursive: true, force: true });
cpSync(`${ui}src`, `${copy}/src`, { recursive: true });
cpSync(`${ui}tsconfig.json`, `${copy}/tsconfig.json`);
const components = new Set(globSync('src/**/*.svelte', { cwd: copy }));
for (const file of components) {
  writeFileSync(`${copy}/${file}-component.ts`, importsOf(readFileSync(`${copy}/${file}`, 'utf8')));
  rmSync(`${copy}/${file}`);
}
for (const file of globSync('src/**/*.ts', { cwd: copy })) {
  writeFileSync(`${copy}/${file}`, toComponents(file, readFileSync(`${copy}/${file}`, 'utf8'), components));
}
const { status } = spawnSync(`${ui}node_modules/.bin/depcruise`, ['src', '--config', `${ui}.dependency-cruiser.cjs`], { cwd: copy, stdio: 'inherit' });
process.exitCode = status ?? 1;
