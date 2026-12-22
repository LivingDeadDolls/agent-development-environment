import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

export const root = fileURLToPath(new URL('../../', import.meta.url));
export const read = (path) => readFileSync(root + path, 'utf8');

/** git が無視しないファイルのうち、パスが合うもの（まだ add していないものも含む）。テストは除く。 */
export function files(pattern) {
  return execFileSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard'], { cwd: root, encoding: 'utf8' })
    .split('\0')
    .filter((p) => pattern.test(p) && !/\/tests\/|\.test\./.test(p) && existsSync(root + p))
    .map((path) => ({ path, text: read(path) }));
}

/** 違反を出して、あれば失敗で終わる。 */
export function finish(problems) {
  for (const p of problems) console.error(p);
  if (problems.length) process.exitCode = 1;
}
