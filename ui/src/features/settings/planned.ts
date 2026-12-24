import type { Translate } from '../../domain/translate.ts';

/** 標準で入れると決めた機能の、設定の見た目。まだ何も保存しない。機能を作るときに、その分類をここから外して、本物の項目に置き換える。 */
export type PlannedPage = 'project';

export interface PlannedRow {
  label: string;
  detail?: string;
  /** 文字の入力欄の、空のときに出す例 */
  example: string;
}

/** 分類の中身。 */
export const planned = (t: Translate): PlannedRow[] => [
  { label: t('settings-project-name'), example: t('settings-project-name-default') },
  { label: t('settings-project-icon'), detail: t('settings-project-icon-detail'), example: t('settings-project-icon-default') },
];
