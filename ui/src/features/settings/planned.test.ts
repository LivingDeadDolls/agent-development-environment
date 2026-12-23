import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { SHORTCUTS } from './planned.ts';

test('ショートカットの一覧は、メニューのキーと同じ', () => {
  const menu = readFileSync(new URL('../../../../apps/desktop/src/menu.rs', import.meta.url), 'utf8');
  const marks: Record<string, string> = { Shift: '⇧', Cmd: '⌘', Enter: '↩' };
  const found = [...menu.matchAll(/phrases::(\w+)\(\)\), true, Some\("([^"]+)"\)/g)].map(([, name, keys]) => {
    const parts = keys.split('+').map((part) => marks[part] ?? part);
    return [name.replaceAll('_', '-'), (parts.includes('⇧') ? ['⇧', ...parts.filter((part) => part !== '⇧')] : parts).join('')];
  });
  assert.ok(found.length > 0);
  assert.deepEqual(found, SHORTCUTS);
});
