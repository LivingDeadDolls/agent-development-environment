import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Page } from '../../domain/page.ts';
import type { PageNews, PagePort } from '../../ports/pages.ts';

/** CLI と同じ名前と引数で頼む（crates/app-core/src/commands/browser.rs）。 */
const run = <T = void>(id: string, args: object) => invoke<T>('run_command', { id, args });

export const tauriPages: PagePort = {
  list: () => run<Page[]>('browser.list', {}),
  open: (task, url) => run<string>('browser.open', { task, url }),
  go: (tab, url) => run('browser.go', { tab, url }),
  act: (tab, act, fresh) => run(`browser.${act}`, { tab, ...(fresh && { fresh }) }),
  answer: (tab, yes, text) => run('browser.answer', { tab, answer: yes ? 'yes' : 'no', text }),
  place: (holes, over, covered) => void invoke('place_pages', { holes, over, covered }),
  focus(tab) {
    const [task, pane] = tab ? tab.split('.').map(Number) : [];
    void invoke('focus_page', { task, pane });
  },
  onNews(act) {
    const listening = listen<PageNews>('page', ({ payload }) => act(payload));
    return () => void listening.then((stop) => stop());
  },
};
