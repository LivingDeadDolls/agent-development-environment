import { spawnSync } from 'node:child_process';
import { cpSync, globSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { importsOf, toComponents } from './imports.mjs';
import { files, finish } from './repo.mjs';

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
// まとめて読み込む書き方は、読み込み先が依存のグラフに出ない
const globs = files(/^ui\/src\/.*\.(ts|svelte)$/).filter(({ text }) => /import\.meta\.glob\b/.test(text));
finish(globs.map(({ path }) => `${path}: import.meta.glob は依存の検査から見えない。1 つずつ import する`));
if (status !== 0) process.exitCode = 1;
