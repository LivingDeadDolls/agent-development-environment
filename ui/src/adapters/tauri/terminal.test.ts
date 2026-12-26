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

test('未送信の打鍵だけを上限までまとめ、送信中の分・応答・Enter・貼り付け・サイズ変更をまたがない', async () => {
  const first = Promise.withResolvers<void>();
  const second = Promise.withResolvers<void>();
  const sending = Promise.withResolvers<void>();
  const calls: unknown[] = [];
  const errors: unknown[] = [];
  const invoke = (name: string, data: Uint8Array, options: { headers: { 'x-reply': string } }) => {
    if (name === 'open_terminal') return 123;
    if (name !== 'write_terminal') return void calls.push(name);
    calls.push([data, options.headers['x-reply']]);
    if (calls.length === 1) return first.promise;
    if (calls.length === 2) {
      sending.resolve();
      return second.promise;
    }
  };
  Object.assign(globalThis, {
    window: { __TAURI_INTERNALS__: { invoke, transformCallback: () => 1 } },
    reportError: (error: unknown) => errors.push(error),
  });
  const size = { cols: 80, rows: 24 };
  const sink = { data() {}, redraw() {}, exit() {}, lost() {} };
  const open = () => tauriTerminals.open(2, 1, size, false, sink);
  const session = await open();
  const big = new Uint8Array(1024 * 1024).fill(97);
  session.write(big, false);
  assert.deepEqual(calls, [[big, 'false']]);
  const view = Uint8Array.of(77, 0xe3, 0x81, 0x82, 78);
  session.write(view.subarray(1, 2), false);
  session.write(view.subarray(2, 4), false);
  view.fill(0);
  assert.equal(calls.length, 1);
  first.resolve();
  await sending.promise;

  const key = (...bytes: number[]) => session.write(Uint8Array.of(...bytes), false);
  for (let i = 0; i < 257; ++i) key(97);
  const reply = Uint8Array.of(27, 91, 48, 110);
  session.write(reply, true);
  session.write(reply, true);
  key(0);
  key(13);
  key(255);
  session.resize(size);
  key(1);
  const paste = new Uint8Array(64 * 1024).fill(98);
  session.write(paste, false);
  key(2);
  session.detach();
  const next = open();
  assert.deepEqual(calls[1], [Uint8Array.of(0xe3, 0x81, 0x82), 'false']);
  second.reject('failed');
  await next;
  assert.deepEqual(errors, ['failed']);
  assert.deepEqual(calls.slice(2), [
    [new Uint8Array(256).fill(97), 'false'],
    [Uint8Array.of(97), 'false'],
    [reply, 'true'],
    [reply, 'true'],
    [Uint8Array.of(0), 'false'],
    [Uint8Array.of(13), 'false'],
    [Uint8Array.of(255), 'false'],
    'resize_terminal',
    [Uint8Array.of(1), 'false'],
    [paste, 'false'],
    [Uint8Array.of(2), 'false'],
    'detach_terminal',
  ]);
});
