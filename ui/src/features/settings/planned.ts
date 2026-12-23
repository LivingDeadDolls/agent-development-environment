import type { Translate } from '../../domain/translate.ts';

/** 標準で入れると決めた機能の、設定の見た目。まだ何も保存しない。機能を作るときに、その分類をここから外して、本物の項目に置き換える。 */
export type PlannedPage = 'project' | 'shortcuts' | 'agents' | 'approval' | 'mcp' | 'notifications' | 'plugins';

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
  agents: [
    {
      title: t('settings-section-start'),
      rows: [
        { label: t('settings-agent'), detail: t('settings-agent-detail'), choice: t('settings-agent-claude'), perProject: true },
        { label: t('settings-model'), choice: t('settings-agent-decides'), perProject: true },
        { label: t('settings-effort'), detail: t('settings-effort-detail'), choice: t('settings-agent-decides'), perProject: true },
      ],
    },
    {
      title: t('settings-section-agents'),
      rows: [
        { label: t('settings-agent-claude'), detail: t('settings-agent-claude-detail'), on: true },
        { label: t('settings-agent-more'), detail: t('settings-agent-more-detail') },
      ],
    },
    { title: t('settings-section-behavior'), rows: [{ label: t('settings-awake'), detail: t('settings-awake-detail'), on: false }] },
  ],
  approval: [
    {
      rows: [
        { label: t('settings-approval'), detail: t('settings-approval-detail'), choice: t('settings-approval-ask'), perProject: true },
        { label: t('settings-approval-rules'), detail: t('settings-approval-rules-detail'), button: t('settings-add'), perProject: true },
      ],
    },
  ],
  mcp: [{ rows: [{ label: t('settings-mcp'), detail: t('settings-mcp-detail'), button: t('settings-add'), perProject: true }] }],
  notifications: [
    { rows: [{ label: t('settings-notify'), on: true }] },
    {
      title: t('settings-section-notify-when'),
      rows: [
        { label: t('settings-notify-approval'), on: true },
        { label: t('settings-notify-done'), on: true },
        { label: t('settings-notify-error'), on: true },
      ],
    },
    {
      title: t('settings-section-notify-how'),
      rows: [
        { label: t('settings-notify-focused'), on: true },
        { label: t('settings-notify-sound'), choice: t('settings-notify-sound-none') },
        { label: t('settings-notify-badge'), on: true },
      ],
    },
  ],
  plugins: [
    {
      title: t('settings-section-plugins'),
      rows: [
        { label: t('settings-plugin-accounts'), detail: t('settings-plugin-accounts-detail'), on: false },
        { label: t('settings-plugin-worktree'), detail: t('settings-plugin-worktree-detail'), on: false },
        { label: t('settings-plugin-diff'), detail: t('settings-plugin-diff-detail'), on: false },
        { label: t('settings-plugin-codex'), detail: t('settings-plugin-codex-detail'), on: false },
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
