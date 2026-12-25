import { createContext } from 'svelte';
import type { Context } from '../domain/draft.ts';
import { isWeb } from '../domain/links.ts';
import { guard } from '../domain/secret.ts';
import type { Format, Translate } from '../domain/translate.ts';
import type { ChatPort } from '../ports/chat.ts';
import type { HostPort } from '../ports/host.ts';
import type { LayoutPort } from '../ports/layout.ts';
import type { ServerPort } from '../ports/server.ts';
import type { TerminalPort } from '../ports/terminal.ts';
import type { ChangeStore } from './changes.svelte.ts';
import type { DiffStore } from './diffs.svelte.ts';
import type { Documents } from './documents.svelte.ts';
import type { Files } from './files.svelte.ts';
import type { SidePanel } from './panel.svelte.ts';
import type { Pages } from './pages.svelte.ts';
import type { Plugins } from './plugins.svelte.ts';
import type { Projects } from './projects.svelte.ts';
import type { Quicks } from './quicks.svelte.ts';
import type { Readings } from './readings.svelte.ts';
import type { ReviewStore } from './reviews.svelte.ts';
import type { Searches } from './search.svelte.ts';
import type { Settings } from './settings.svelte.ts';
import { Tabs } from './tabs.svelte.ts';
import { toMessage } from './to-message.ts';
import type { Updates } from './updates.svelte.ts';
import type { Words } from './words.svelte.ts';
import type { Workspace } from './workspace.svelte.ts';

/** 画面が使うもの。 */
export interface AppContext {
  /** 外から届いた文（Message）を引く口 */
  format: Format;
  words: Words;
  workspace: Workspace;
  projects: Projects;
  settings: Settings;
  plugins: Plugins;
  pages: Pages;
  files: Files;
  documents: Documents;
  searches: Searches;
  changes: ChangeStore;
  diffs: DiffStore;
  reviews: ReviewStore;
  panel: SidePanel;
  updates: Updates;
  readings: Readings;
  quicks: Quicks;
  layouts: LayoutPort;
  terminals: TerminalPort;
  servers: ServerPort;
  chats: ChatPort;
  host: Pick<HostPort, 'version' | 'act' | 'onMenu' | 'nextKeys' | 'stopKeys' | 'composing' | 'onChange' | 'onNotice' | 'onNoticeOpened' | 'openNotice' | 'showTab' | 'openNoticeSettings' | 'openAccessSettings' | 'wantedProject' | 'commandLink' | 'setCommandLink' | 'onDrop' | 'onDrag' | 'dragFiles' | 'copy' | 'copyFiles' | 'pastedFiles' | 'paste' | 'saveText' | 'clipboardFiles' | 'keepFiles'>;
}

const [getApp, provideApp] = createContext<AppContext>();
export { provideApp };

export const getTranslate = () => getApp().format as Translate;
export const getFormat = () => getApp().format;
export const getWorkspace = () => getApp().workspace;
export const getProjects = () => getApp().projects;
export const getSettings = () => getApp().settings;
export const getPlugins = () => getApp().plugins;
export const getPages = () => getApp().pages;
export const getFiles = () => getApp().files;
export const getDocuments = () => getApp().documents;
export const getSearches = () => getApp().searches;
export const getChanges = () => getApp().changes;
export const getDiffs = () => getApp().diffs;
export const getReviews = () => getApp().reviews;
export const getPanel = () => getApp().panel;
export const getUpdates = () => getApp().updates;
export const getReadings = () => getApp().readings;
export const getQuicks = () => getApp().quicks;
export const getTerminals = () => getApp().terminals;
export const getServers = () => getApp().servers;
export const getChats = () => getApp().chats;
export const getLayouts = () => getApp().layouts;
export const getHost = () => getApp().host;

/**
 * 会話の入力欄に、文脈（ファイルや差分の行、ターミナルの出力、Web ページの要素など）を付ける口。送りはしない。
 * タスクで使っている会話に付け、そのタブへ移る（会話が無ければ開く）。失敗は、ほかの失敗と同じ所に出し、false を返す。
 */
export function getAttach(): (task: number, context: Context) => Promise<boolean> {
  const { chats, host, workspace } = getApp();
  return async (task, context) => {
    try {
      // 選んだ所に鍵があれば、名前に置き換える（付けた文は、会話の記録に残る）
      await host.showTab(await chats.attach({ task }, { ...context, text: guard(context.text, 1).text }));
      return true;
    } catch (e) {
      workspace.error = toMessage(e);
      return false;
    }
  };
}

/** タスクのタブを開く口。失敗は、ほかの失敗と同じ所に出す。 */
export function getOpenTabs(): (task: number) => Tabs {
  const { layouts, workspace, settings, documents, pages } = getApp();
  return (task) => new Tabs(
      task,
      layouts,
      (error) => (workspace.error = error),
      () => settings.config.general.confirm_close,
      // ページは画面の外にあるので、そこで打っている間、画面の document は使われていないことになる
      () => document.hasFocus() || pages.focused !== null,
      (panes) => documents.unsaved(task, panes),
      (paths) => documents.drop(task, paths),
    );
}

/**
 * ターミナルと会話のリンクを開く口。Web のものは、設定した所で開き、other なら、もう一方（アプリの中と、既定のブラウザー）で開く。
 * ほかは、ファイルのパスなど。pane は、リンクのあるペイン。at は、パスに付いていた行と桁。失敗は、画面に出す。
 */
export function getOpenLink() {
  const { terminals, pages, settings, workspace, host } = getApp();
  return async (task: number, pane: number, target: string, at: number[], other = false): Promise<void> => {
    const { links } = settings.config.browser;
    try {
      if (!isWeb(target) || (links === 'outside') !== other) return await terminals.openLink(task, pane, target, at);
      await host.showTab(await pages.port.open(task, target, links === 'split' ? `${task}.${pane}` : null));
    } catch (e) {
      workspace.error = toMessage(e);
    }
  };
}

/** 実行して、失敗したら画面に出す文を返す口（Dialog の run に渡す）。 */
export function getAttempt(): (act: () => Promise<unknown>) => Promise<string | null> {
  const { format } = getApp();
  return async (act) => {
    try {
      await act();
      return null;
    } catch (e) {
      const { key, args } = toMessage(e);
      return format(key, args);
    }
  };
}
