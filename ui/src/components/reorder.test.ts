import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

// ほかのテストと同時に動くので、キャッシュを分ける
const vite = await createServer({ root: fileURLToPath(new URL('../..', import.meta.url)), cacheDir: 'node_modules/.vite-reorder-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
after(() => vite.close());

// ドラッグは窓で受ける
const listeners = new Map<string, (event: object) => void>();
Object.assign(globalThis, { addEventListener: (name: string, act: (event: object) => void) => listeners.set(name, act), removeEventListener: (name: string) => listeners.delete(name) });
const send = (name: string, event: object) => listeners.get(name)?.(event);

for (const axis of ['x', 'y'] as const) {
  test(`ドラッグした場所に入れ、押しただけなら動かさない（${axis}）`, async () => {
    const { Reorder } = await vite.ssrLoadModule('/src/components/reorder.svelte.ts');
    // 100 ずつの幅で並んだ 3 つ
    const elements = [0, 100, 200].map((at) => ({ getBoundingClientRect: () => ({ left: at, width: 100, top: at, height: 100 }) }));
    const drops: [number, number][] = [];
    const reorder = new Reorder(axis, () => [1, 2, 3], () => elements, (id: number, index: number) => drops.push([id, index]));
    const at = (place: number, buttons = 1) => ({ button: 0, buttons, clientX: axis === 'x' ? place : 0, clientY: axis === 'y' ? place : 0, currentTarget: { setPointerCapture() {} } });

    reorder.press(at(10), 1);
    send('pointermove', at(12));
    send('pointerup', {});
    assert.deepEqual(drops, []);

    reorder.press(at(10), 1);
    send('pointermove', at(260));
    assert.deepEqual([1, 2, 3].map((id) => reorder.classes(id)), [
      { dragged: true, before: false, after: false },
      { dragged: false, before: false, after: false },
      { dragged: false, before: false, after: true },
    ]);
    send('pointermove', at(170));
    assert.equal(reorder.classes(3).before, true);
    send('pointerup', {});
    assert.deepEqual(drops, [[1, 1]]);

    // 外で放した
    reorder.press(at(10), 1);
    send('pointermove', at(260));
    send('pointermove', at(260, 0));
    send('pointerup', {});
    assert.equal(drops.length, 1);

    // 途中の Esc でやめた
    reorder.press(at(10), 1);
    send('pointermove', at(260));
    send('keydown', { key: 'Escape', preventDefault() {}, stopPropagation() {} });
    send('pointerup', {});
    assert.equal(drops.length, 1);
  });
}

test('並びの外に持っていくと、外に落ちる', async () => {
  const { Reorder } = await vite.ssrLoadModule('/src/components/reorder.svelte.ts');
  const done: string[] = [];
  const outside = { over: (event: { clientY: number }) => event.clientY > 50, drop: (id: number) => done.push(`外 ${id}`), leave: () => {} };
  const elements = [0, 100].map((left) => ({ getBoundingClientRect: () => ({ left, width: 100, top: 0, height: 20 }) }));
  const reorder = new Reorder('x', () => [1, 2], () => elements, (id: number, index: number) => done.push(`中 ${id} ${index}`), outside);
  const at = (clientX: number, clientY: number) => ({ button: 0, buttons: 1, clientX, clientY, currentTarget: { setPointerCapture() {} } });
  reorder.press(at(10, 10), 1);
  send('pointermove', at(10, 300));
  assert.deepEqual(reorder.classes(2), { dragged: false, before: false, after: false });
  send('pointerup', {});
  reorder.press(at(10, 10), 1);
  send('pointermove', at(10, 300));
  send('pointermove', at(190, 10));
  send('pointerup', {});
  assert.deepEqual(done, ['外 1', '中 1 1']);
});
