import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

// ほかのテストと同時に動くので、キャッシュを分ける
const vite = await createServer({ root: fileURLToPath(new URL('../..', import.meta.url)), cacheDir: 'node_modules/.vite-reorder-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
after(() => vite.close());

for (const axis of ['x', 'y'] as const) {
  test(`ドラッグした場所に入れ、押しただけなら動かさない（${axis}）`, async () => {
    const { Reorder } = await vite.ssrLoadModule('/src/components/reorder.svelte.ts');
    // 100 ずつの幅で並んだ 3 つ
    const elements = [0, 100, 200].map((at) => ({ getBoundingClientRect: () => ({ left: at, width: 100, top: at, height: 100 }) }));
    const drops: [number, number][] = [];
    const reorder = new Reorder(axis, () => [1, 2, 3], () => elements, (id: number, index: number) => drops.push([id, index]));
    const at = (place: number, buttons = 1) => ({ button: 0, buttons, clientX: axis === 'x' ? place : 0, clientY: axis === 'y' ? place : 0, currentTarget: { setPointerCapture() {} } });

    reorder.press(at(10), 1);
    reorder.move(at(12));
    reorder.release();
    assert.deepEqual(drops, []);

    reorder.press(at(10), 1);
    reorder.move(at(260));
    assert.deepEqual([1, 2, 3].map((id) => reorder.classes(id)), [
      { dragged: true, before: false, after: false },
      { dragged: false, before: false, after: false },
      { dragged: false, before: false, after: true },
    ]);
    reorder.move(at(170));
    assert.equal(reorder.classes(3).before, true);
    reorder.release();
    assert.deepEqual(drops, [[1, 1]]);

    // 外で放した
    reorder.press(at(10), 1);
    reorder.move(at(260));
    reorder.move(at(260, 0));
    reorder.release();
    assert.equal(drops.length, 1);
  });
}
