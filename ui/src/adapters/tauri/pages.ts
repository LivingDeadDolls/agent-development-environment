import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { AllowedSite, LinkPreview, Page, Picture, Saving, Server, Visit } from '../../domain/page.ts';
import type { PageNews, PagePort } from '../../ports/pages.ts';

/** CLI と同じ名前と引数で頼む（crates/app-core/src/commands/browser.rs）。 */
const run = <T = void>(id: string, args: object) => invoke<T>('run_command', { id, args });

/** タブの名前（`<タスク>.<ペイン>`）を、番号に分ける。 */
function placeOf(tab: string): { task?: number; pane?: number } {
  const [task, pane] = tab.split('.').map(Number);
  return { task, pane };
}

export const tauriPages: PagePort = {
  list: () => run<Page[]>('browser.list', {}),
  go: (tab, url) => run('browser.go', { tab, url }),
  act: (tab, act, fresh) => run(`browser.${act}`, { tab, ...(fresh && { fresh }) }),
  answer: (tab, turn, yes, text, always) => run('browser.answer', { tab, turn, answer: yes ? 'yes' : 'no', text, always }),
  place: (holes, over, covered) => void invoke('place_pages', { holes, over, covered }),
  focus(tab) {
    const { task, pane } = tab ? placeOf(tab) : {};
    void invoke('focus_page', { task, pane });
  },
  tool(tab, name, args) {
    const { task, pane } = placeOf(tab);
    return invoke('page_tool', { task, pane, name, args });
  },
  size: (tab, size, mobile) => run('browser.size', { tab, size, mobile }),
  scheme: (tab, scheme) => run('browser.scheme', { tab, scheme }),
  zoom: (tab, percent) => run('browser.zoom', { tab, percent }),
  inspect: (tab, target) => run<string>('browser.inspect', { tab, target }),
  note: (tab, target, text, kind) => run('browser.note', { tab, target, text, kind }),
  unnote: (tab, note) => run('browser.unnote', { tab, note }),
  notes: (tab) => run<string | null>('browser.notes', { tab }),
  give: (tab, to, text, file) => run('browser.give', { tab, text, file, ...('tab' in to ? { to: to.tab } : to) }),
  shoot(tab, area) {
    const { task, pane } = placeOf(tab);
    return invoke<Picture>('shoot_page', { task, pane, area });
  },
  keepPicture: async (png) => invoke<Picture>('keep_picture', new Uint8Array(await png.arrayBuffer())),
  open: (task, url, beside, profile) => run<string>('browser.open', { task, url, beside, profile }),
  history: () => run<Visit[]>('browser.history', { count: 5000 }),
  forgetHistory: (since) => run('browser.forget', { since }),
  servers: (task) => run<Server[]>('browser.servers', { task }),
  downloads: () => run<Saving[]>('browser.downloads', {}),
  download: (act, download) => run(`browser.download-${act}`, { download }),
  preview: (url) => invoke<LinkPreview | null>('link_preview', { url }),
  frame(tab) {
    const { task, pane } = placeOf(tab);
    return invoke<string>('page_frame', { task, pane });
  },
  keepRecording: async (movie) => invoke<string>('keep_recording', new Uint8Array(await movie.arrayBuffer())),
  addProfile: (name) => run('browser.profile-add', { name }),
  renameProfile: (profile, name) => run('browser.profile-rename', { profile, name }),
  removeProfile: (profile) => run('browser.profile-remove', { profile }),
  setOwn: (project, item, value) => run(value === null ? 'config.reset' : 'config.set', { key: `browser.${item}`, project, ...(value !== null && { value }) }),
  clear: (profile) => run('browser.clear', { profile }),
  sites: () => run<AllowedSite[]>('browser.sites', {}),
  forgetSite: (site) => run('browser.site-forget', { site }),
  onNews(act) {
    const listening = listen<PageNews>('page', ({ payload }) => act(payload));
    return () => void listening.then((stop) => stop());
  },
};
