import type { Translate } from '../../domain/translate.ts';

/** 標準で入れると決めた機能の、設定の見た目。まだ何も保存しない。機能を作るときに、その分類をここから外して、本物の項目に置き換える。 */
export type PlannedPage = 'project' | 'shortcuts';

export interface PlannedRow {
  label: string;
  detail?: string;
  /** 文字の入力欄の、空のときに出す例 */
  example?: string;
  keys?: string;
}

/** メニューのキー。apps/desktop/src/menu.rs と同じ（planned.test.ts で確かめる） */
export const SHORTCUTS = [
  ['menu-settings', '⌘,'],
  ['menu-tab-new', '⌘T'],
  ['menu-pane-close', '⌘W'],
  ['menu-find', '⌘F'],
  ['menu-split-right', '⌘D'],
  ['menu-split-down', '⇧⌘D'],
  ['menu-pane-zoom', '⇧⌘↩'],
  ['menu-panel', '⌘L'],
  ['menu-panel-files', '⇧⌘E'],
  ['menu-tab-next', '⌃⇥'],
  ['menu-tab-previous', '⌃⇧⇥'],
] as const;

/** 分類の中身。 */
export const planned = (t: Translate, page: PlannedPage): PlannedRow[] =>
  page === 'shortcuts'
    ? SHORTCUTS.map(([key, keys]) => ({ label: t(key), keys }))
    : [
        { label: t('settings-project-name'), example: t('settings-project-name-default') },
        { label: t('settings-project-icon'), detail: t('settings-project-icon-detail'), example: t('settings-project-icon-default') },
      ];
