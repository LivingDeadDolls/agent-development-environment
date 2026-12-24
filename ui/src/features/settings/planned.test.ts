import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { SHORTCUTS } from './planned.ts';

test('ショートカットの一覧は、メニューのキーと同じ', () => {
  const menu = readFileSync(new URL('../../../../apps/desktop/src/menu.rs', import.meta.url), 'utf8');
  const marks: Record<string, string> = { Ctrl: '⌃', Alt: '⌥', Shift: '⇧', Cmd: '⌘', Enter: '↩', Tab: '⇥' };
  const found = [...menu.matchAll(/phrases::(\w+)\(\)\),\s*true,\s*Some\("([^"]+)"\)/g)].map(([, name, keys]) => {
    const parts = keys.split('+').map((part) => marks[part] ?? part);
    // macOS が並べる順
    const order = ['⌃', '⌥', '⇧', '⌘'];
    return [name.replaceAll('_', '-'), [...order.filter((mark) => parts.includes(mark)), ...parts.filter((part) => !order.includes(part))].join('')];
  });
  assert.ok(found.length > 0);
  assert.deepEqual(found, SHORTCUTS);
});
