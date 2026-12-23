import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { test } from 'node:test';
import { droppedText } from './shell-path.ts';

test('シェルが、元のパスとして読む', () => {
  const paths = ['/a/日本語 1.png', "/a/it's $HOME `x` \"q\" \\ (1)[2]{3}&;|<>*?!#~.txt", '/a/-b=c,d:e@f%g+h', '/a/絵😀'];
  const args = droppedText([...paths, '/a/x\nrm', '/a/x\x1b[201~']);
  for (const shell of ['/bin/sh', '/bin/zsh']) {
    assert.equal(execFileSync(shell, ['-c', `printf '%s\\n' ${args}`], { encoding: 'utf8' }), `${paths.join('\n')}\n`);
  }
});
