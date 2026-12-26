import assert from 'node:assert/strict';
import { test } from 'node:test';
import { releaseUrl } from './release-url.mjs';

test('配布する URL に利用者名、パスワード、クエリ、フラグメントを残さない', () => {
  const remote = 'https://name:p%40ss@example.invalid:8443/team/app.git?token=private#local\n';
  assert.equal(releaseUrl(remote), 'https://example.invalid:8443/team/app');
  assert.equal(releaseUrl('https://private@example.invalid/team/app'), 'https://example.invalid/team/app');
});

test('Actions と手元の Git の指定から同じ配布先を作る', () => {
  const expected = 'https://example.invalid/team/app';
  for (const remote of [expected, expected + '.git/', 'git@example.invalid:team/app.git', 'ssh://git@example.invalid/team/app.git']) {
    assert.equal(releaseUrl(remote), expected);
  }
  for (const remote of ['/tmp/repo', 'https://name:private@', 'https://example.invalid/', 'http://example.invalid/team/app']) {
    assert.equal(releaseUrl(remote), null);
  }
});
