import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type { Translate } from '../../domain/translate.ts';
import { planned, SHORTCUTS } from './planned.ts';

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

test('プロジェクトの設定には、そこで変えられる項目だけが並び、初めは全体と同じ値になる', () => {
  const t = ((key: string) => key) as Translate;
  assert.deepEqual(planned(t, 'notifications', true), []);
  const [section, ...rest] = planned(t, 'agents', true);
  assert.deepEqual(rest, []);
  assert.deepEqual(
    section.rows.map(({ label, choice }) => [label, choice]),
    [
      ['settings-agent', 'settings-inherit'],
      ['settings-model', 'settings-inherit'],
      ['settings-effort', 'settings-inherit'],
    ],
  );
  assert.equal(planned(t, 'approval', true)[0].rows[1].choice, undefined);
});
