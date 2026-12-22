import { createContext } from 'svelte';
import type { Format, Translate } from '../domain/translate.ts';
import type { TerminalPort } from '../ports/terminal.ts';
import { toMessage } from './to-message.ts';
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
