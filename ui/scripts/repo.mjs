import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { stringsOf } from './strings.mjs';

export const root = fileURLToPath(new URL('../../', import.meta.url));
export const read = (path) => readFileSync(root + path, 'utf8');
const run = (command, args) => execFileSync(command, args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 });

/** git が無視しないファイルのうち、パスが合うもの（まだ add していないものも含む）。テストは除く。 */
export function files(pattern) {
  return run('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard'])
    .split('\0')
    .filter((p) => pattern.test(p) && !/\/tests\/|\.test\./.test(p) && existsSync(root + p))
    .map((path) => ({ path, text: read(path) }));
}

/** 画面とプラグインのコードに書かれた文字列。 */
export const uiStrings = () =>
  files(/^(ui\/src|plugins)\/.*(?<!\.gen)\.(svelte|html|ts|js|mjs)$|^ui\/index\.html$/).flatMap(({ path, text }) => stringsOf(path, text));

/** Rust の文字列と文言、同梱プラグインのコマンド名。開発者だけが読む検査のコード（crates/checks）の文字列は除く。 */
export function readRust() {
  const { strings, phrases, programs } = JSON.parse(run('cargo', ['run', '-q', '--locked', '-p', 'checks', '--bin', 'read-rust']));
  return { strings: strings.filter((s) => !s.path.startsWith('crates/checks/')), phrases, programs };
}

/** 違反を出して、あれば失敗で終わる。 */
export function finish(problems) {
  for (const p of problems) console.error(p);
  if (problems.length) process.exitCode = 1;
}
