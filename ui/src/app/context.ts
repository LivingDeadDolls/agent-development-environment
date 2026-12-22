import { createContext } from 'svelte';
import type { Format, Translate } from '../domain/translate.ts';
import type { TerminalPort } from '../ports/terminal.ts';
import type { Workspace } from './workspace.svelte.ts';

/** 画面が使うもの。 */
export interface AppContext {
  /** 外から届いた文（Message）を引く口 */
  format: Format;
  workspace: Workspace;
  terminals: TerminalPort;
}

const [getApp, provideApp] = createContext<AppContext>();
export { provideApp };

export const getTranslate = () => getApp().format as Translate;
export const getFormat = () => getApp().format;
export const getWorkspace = () => getApp().workspace;
export const getTerminals = () => getApp().terminals;
