import assert from 'node:assert/strict';
import test from 'node:test';
import { graphOf, type Lane } from './history.ts';

/** 「子 親 親」の並び */
const graph = (...lines: string[]) =>
  graphOf(
    lines.map((line) => {
      const [id, ...parents] = line.split(' ') as [string, ...string[]];
      return { id, parents, author: '', time: 0, subject: '', refs: [] };
    }),
  );
/** 点の列と、通る線・入る線・出る線の列 */
const shown = (rows: ReturnType<typeof graph>) => {
  const all = (lanes: Lane[]) => lanes.map(({ at }) => at);
  return rows.map(({ commit, at, passes, joins, forks }) => `${commit.id}@${at} |${all(passes)} ^${all(joins)} v${all(forks)}`);
};

test('枝分かれと合流が、同じ列のまま下へ続く', () => {
  assert.deepEqual(shown(graph('c b', 'b a', 'a')), ['c@0 | ^ v0', 'b@0 | ^0 v0', 'a@0 | ^0 v']);
  // main の m2 に、topic（t2・t1）を取り込んだ
  const rows = graph('m2 m1 t2', 't2 t1', 'm1 r', 't1 r', 'r');
  assert.deepEqual(shown(rows), ['m2@0 | ^ v0,1', 't2@1 |0 ^1 v1', 'm1@0 |1 ^0 v0', 't1@1 |0 ^1 v1', 'r@0 | ^0,1 v']);
  assert.equal(rows[1]!.color, rows[3]!.color, '同じ枝は、同じ色');
  assert.notEqual(rows[0]!.color, rows[1]!.color);
});

test('別々の先端は別の列になり、終わった列は次に使われ、続きの無い親はそのまま下へ抜ける', () => {
  assert.deepEqual(shown(graph('x a', 'y a', 'a', 'z q')), ['x@0 | ^ v0', 'y@1 |0 ^ v1', 'a@0 | ^0,1 v', 'z@0 | ^ v0']);
  const [first] = graph('m a b c');
  assert.deepEqual([first!.forks.map(({ at }) => at), first!.width], [[0, 1, 2], 3]);
  // もう待っている線のある親には、その線へつなぐ
  assert.deepEqual(shown(graph('x a', 'y b a', 'a', 'b')), ['x@0 | ^ v0', 'y@1 |0 ^ v1,0', 'a@0 |1 ^0 v', 'b@1 | ^1 v']);
  assert.deepEqual(graph(), []);
});
