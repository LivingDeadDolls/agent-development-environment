import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fileKind } from './file-kinds.ts';

test('ファイルの種類は、決まった名前、拡張子の順に決め、知らなければ無い', () => {
  const kind = (path: string) => {
    const found = fileKind(path);
    return found && ('logo' in found ? found.logo : found.icon);
  };
  for (const [paths, expected] of [
    ['src/a.ts a.d.ts A.TS', 'typescript'],
    ['package.json', 'braces'],
    ['package-lock.json pnpm-lock.yaml Cargo.lock yarn.lock', 'lock'],
    ['.gitignore a/.gitattributes', 'git'],
    ['Dockerfile Dockerfile.dev compose.yaml docker-compose.dev.yml .dockerignore', 'docker'],
    ['.env .env.local config.yaml .editorconfig', 'gear'],
    ['README.md', 'markdown'],
    ['logo.PNG icon.svg', 'image'],
    // 拡張子の無いもの、知らないもの、フォルダの名前の中の点、オブジェクトが初めから持つ名前
    ['LICENSE a.unknown v1.ts/README ts a.constructor a.', null],
  ] as const) for (const path of paths.split(' ')) assert.equal(kind(path), expected, path);
});
