import assert from 'node:assert/strict';
import { test } from 'node:test';
import { projectLabel } from './workspace.ts';

const labels = (...projects: [name: string, path: string][]) => {
  const all = projects.map(([name, path], id) => ({ id, name, path, folder_name: '', icon: null }));
  return all.map((project) => projectLabel(project, all));
};

test('同じ名前のプロジェクトには、見分けられる分だけ場所を付ける', () => {
  assert.deepEqual(labels(['web', '/w/web'], ['api', '/w/api']), ['web', 'api']);
  assert.deepEqual(labels(['site', '/w/web'], ['site', '/w/api'], ['api', '/w/x']), ['site (web)', 'site (api)', 'api']);
  assert.deepEqual(labels(['web', '/w/a/web'], ['web', '/w/b/web']), ['web (a/web)', 'web (b/web)']);
  // 片方の場所が、もう片方の終わりと同じ
  assert.deepEqual(labels(['web', '/a/web'], ['web', '/w/a/web']), ['web (/a/web)', 'web (w/a/web)']);
});
