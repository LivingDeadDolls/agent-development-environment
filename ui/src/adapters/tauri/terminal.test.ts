import assert from 'node:assert/strict';
import { test } from 'node:test';
import { tauriTerminals } from './terminal.ts';

test('入力の送り直しを待つ間、同じペインの続き・切断・開き直しだけが待つ', async () => {
  const blocked = Promise.withResolvers<void>();
  const calls: unknown[][] = [];
  const errors: unknown[] = [];
  const id = 2 ** 32 + 1;
  let listener = id;
  const invoke = (name: string, args: unknown, options?: { headers: unknown }) => {
    if (name === 'open_terminal') {
      calls.push([name, listener]);
      return listener++;
    }
    calls.push([name, args, options?.headers]);
    if (calls.length === 2) return blocked.promise;
  };
  Object.assign(globalThis, {
    window: { __TAURI_INTERNALS__: { invoke, transformCallback: () => 1 } },
    reportError: (error: unknown) => errors.push(error),
  });
  const size = { cols: 80, rows: 24 };
  const sink = { data() {}, redraw() {}, exit() {}, lost() {} };
  const open = (pane: number) => tauriTerminals.open(1, pane, size, false, sink);
  const first = await open(1);
  const data = Uint8Array.from({ length: 258 }, (_, i) => i - 1);
  const all = data.slice(1, -1);
  first.write(Uint8Array.of(0xe3), false);
  first.write(Uint8Array.of(0x81, 0x82), true);
  first.write(data.subarray(1, -1), false);
  data.fill(0);
  first.write(new Uint8Array(), false);
  first.resize(size);
  first.detach();
  const next = open(1);
  const other = await open(2);
  other.write(Uint8Array.of(13), false);
  const write = (listener: number, bytes: Uint8Array, reply = false) => ['write_terminal', bytes, { 'x-listener': String(listener), 'x-reply': String(reply) }];
  assert.deepEqual(calls, [
    ['open_terminal', id],
    write(id, Uint8Array.of(0xe3)),
    ['open_terminal', id + 1],
    write(id + 1, Uint8Array.of(13)),
  ]);
  // 失敗しても、その後の入力や切断は止めない。
  blocked.reject('failed');
  const reopened = await next;
  reopened.write(Uint8Array.of(27), false);
  assert.deepEqual(errors, ['failed']);
  assert.deepEqual(calls.slice(4), [
    write(id, Uint8Array.of(0x81, 0x82), true),
    write(id, all),
    write(id, new Uint8Array()),
    ['resize_terminal', { listener: id, size }, undefined],
    ['detach_terminal', { listener: id, drawn: 0 }, undefined],
    ['open_terminal', id + 2],
    write(id + 2, Uint8Array.of(27)),
  ]);
});
