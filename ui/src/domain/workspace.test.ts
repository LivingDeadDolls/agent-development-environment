import assert from 'node:assert/strict';
import { test } from 'node:test';
import { projectLabel, projectLabels, type Project } from './workspace.ts';

const projectsOf = (projects: [name: string, path: string][]) => projects.map(([name, path], id) => ({ id, name, path, folder_name: '', icon: null }));

const labelsOf = (all: Project[]) => {
  const labels = projectLabels(all);
  const result = all.map(({ id }) => labels.get(id));
  assert.deepEqual(result, all.map((project) => projectLabel(project, all)));
  return result;
};

test('同じ名前のプロジェクトには、見分けられる分だけ場所を付ける', () => {
  const labels = (...projects: [name: string, path: string][]) => labelsOf(projectsOf(projects));
  assert.deepEqual(labels(['web', '/w/web'], ['api', '/w/api']), ['web', 'api']);
  assert.deepEqual(labels(['site', '/w/web'], ['site', '/w/api'], ['api', '/w/x']), ['site (web)', 'site (api)', 'api']);
  assert.deepEqual(labels(['web', '/w/a/web'], ['web', '/w/b/web']), ['web (a/web)', 'web (b/web)']);
  // 片方の場所が、もう片方の終わりと同じ
  assert.deepEqual(labels(['web', '/a/web'], ['web', '/w/a/web']), ['web (/a/web)', 'web (w/a/web)']);
});

test('見分けるのに要る長さは、同名の中でも 1 件ずつ違う。並べ替えても変わらない', () => {
  const all = projectsOf([
    ['site', '/one/src/web'],
    ['site', '/two/src/web'],
    ['site', '/three/web'],
    ['site', '/one/api'],
    ['other', '/one/src/web'],
    ['site', '/one/src/web'],
  ]);
  const expected = ['site (/one/src/web)', 'site (two/src/web)', 'site (three/web)', 'site (api)', 'other', 'site (/one/src/web)'];
  assert.deepEqual(labelsOf(all), expected);
  assert.deepEqual(labelsOf(all.toReversed()), expected.toReversed());
});

test('空白・空の階層・Unicode の表記の違いをそのまま比べ、単独で求めた表示名と一致する', () => {
  const deep = '/src'.repeat(32);
  const all = projectsOf([
    [' web ', '/a/ '], [' web ', '/b/ '], ['web', '/a/ '],
    ['dir', '/a//'], ['dir', '/b//'], ['dir', '/b/'], ['dir', ''],
    ['café', '/a/web'], ['cafe\u0301', '/b/web'],
    ['site', '/a/café'], ['site', '/a/cafe\u0301'],
    ['api', '/one' + deep], ['api', '/two' + deep], ['api', 'src'],
  ]);
  for (let size = 0; size <= all.length; size++) labelsOf(all.slice(0, size));
});
