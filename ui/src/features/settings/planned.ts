import type { Translate } from '../../domain/translate.ts';

/** 標準で入れると決めた機能の、設定の見た目。まだ何も保存しない。機能を作るときに、その分類をここから外して、本物の項目に置き換える。 */
export type PlannedPage = 'project' | 'shortcuts' | 'plugins';

export interface PlannedRow {
  label: string;
  detail?: string;
  /** スイッチ（値は初期値） */
  on?: boolean;
  /** 1 つを選ぶ欄の、初期値 */
  choice?: string;
  /** 文字の入力欄の、空のときに出す例 */
  example?: string;
  button?: string;
  keys?: string;
  /** プロジェクトごとに変えられる */
  perProject?: boolean;
}

export interface PlannedSection {
  title?: string;
  rows: PlannedRow[];
}

/** メニューのキー。apps/desktop/src/menu.rs と同じ（planned.test.ts で確かめる） */
export const SHORTCUTS = [
  ['menu-settings', '⌘,'],
  ['menu-tab-new', '⌘T'],
  ['menu-pane-close', '⌘W'],
  ['menu-find', '⌘F'],
  ['menu-pane-zoom', '⇧⌘↩'],
] as const;

const pages = (t: Translate): Record<PlannedPage, PlannedSection[]> => ({
  project: [
    {
      rows: [
        { label: t('settings-project-name'), detail: t('settings-project-name-detail'), example: t('settings-project-name-default'), perProject: true },
        { label: t('settings-project-icon'), detail: t('settings-project-icon-detail'), example: t('settings-project-icon-default'), perProject: true },
      ],
    },
  ],
  shortcuts: [{ rows: SHORTCUTS.map(([key, keys]) => ({ label: t(key), keys })) }],
  plugins: [
    {
      title: t('settings-section-plugins'),
      rows: [
        { label: t('settings-plugin-claude'), detail: t('settings-plugin-claude-detail'), on: false },
        { label: t('settings-plugin-codex'), detail: t('settings-plugin-codex-detail'), on: false },
        { label: t('settings-plugin-accounts'), detail: t('settings-plugin-accounts-detail'), on: false },
        { label: t('settings-plugin-worktree'), detail: t('settings-plugin-worktree-detail'), on: false },
        { label: t('settings-plugin-diff'), detail: t('settings-plugin-diff-detail'), on: false },
        { label: t('settings-plugin-add'), detail: t('settings-plugin-add-detail'), button: t('settings-plugin-folder') },
      ],
    },
    { title: t('settings-plugin-accounts'), rows: [{ label: t('settings-account'), detail: t('settings-account-detail'), choice: t('settings-account-usual'), perProject: true }] },
  ],
});

/** 分類の中身。inProject は、1 つのプロジェクトの設定を開いているとき。そこで変えられる項目だけになり、初めは全体と同じ値になる。 */
export function planned(t: Translate, page: PlannedPage, inProject: boolean): PlannedSection[] {
  const sections = pages(t)[page];
  if (!inProject) return sections;
  const own = ({ choice, ...row }: PlannedRow): PlannedRow => ({ ...row, choice: choice && t('settings-inherit'), perProject: false });
  return sections.map(({ title, rows }) => ({ title, rows: rows.filter((row) => row.perProject).map(own) })).filter(({ rows }) => rows.length);
}
