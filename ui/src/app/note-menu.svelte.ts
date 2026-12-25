import type { MenuItem } from '../components/MenuList.svelte';
import { baseName } from '../domain/document.ts';
import { placeOf, type Note, type Places, type Recipient } from '../domain/review.ts';
import type { Translate } from '../domain/translate.ts';
import type { LayoutPort } from '../ports/layout.ts';
import { agentsIn, type Agent } from './agents.ts';
import type { Plugins } from './plugins.svelte.ts';
import type { TaskReview } from './reviews.svelte.ts';

/** 一覧に出す、メモの初めの文字の数 */
const SHOWN = 40;

/** 付けたメモを、エージェントに渡すメニュー。差分とファイルの画面で使う。 */
export class NoteMenu {
  #agents = $state.raw<Agent[]>([]);
  sending = $state(false);
  readonly #review: TaskReview;
  readonly #plugins: Plugins;
  readonly #layouts: LayoutPort;
  readonly #t: Translate;

  constructor(review: TaskReview, plugins: Plugins, layouts: LayoutPort, t: Translate) {
    this.#review = review;
    this.#plugins = plugins;
    this.#layouts = layouts;
    this.#t = t;
  }

  /** 渡せる相手を調べる。メニューを開くときに呼ぶ */
  look = async (): Promise<void> => {
    this.#agents = await agentsIn(this.#review.task, this.#layouts, this.#plugins.isAgent, this.#t).catch(() => []);
  };

  /** まだ渡していない数 */
  get left(): number {
    return this.#review.now.notes.filter(({ sent }) => !sent).length;
  }

  async #send(to: Recipient): Promise<void> {
    if (this.sending) return;
    this.sending = true;
    await this.#review.send(to);
    this.sending = false;
  }

  /** places は、メモの今の行。onShow は、メモのある所を見せる。 */
  items(places: Places, onShow: (note: Note) => void): MenuItem[] {
    const t = this.#t;
    const { notes } = this.#review.now;
    const face = (icon: string | null): MenuItem['icon'] => (icon ? { image: icon } : 'plug');
    const items: MenuItem[] = [];
    if (this.left) {
      items.push(...this.#agents.map(({ tab, name, command }) => ({ label: t('note-send', { name }), icon: command ? face(this.#plugins.iconOf(command)) : ('chat' as const), onclick: () => void this.#send({ tab }) })));
      items.push(...this.#plugins.starters.map(({ plugin, title, icon }) => ({ label: t('note-send-new', { name: title }), icon: face(icon), onclick: () => void this.#send({ agent: plugin, chat: false }) })));
      items.push(...this.#plugins.agents.map(({ id, name, icon }) => ({ label: t('note-send-chat', { name }), icon: face(icon), onclick: () => void this.#send({ agent: id, chat: true }) })));
    }
    const line = (note: Note) => `${baseName(note.path)}:${placeOf(note, places)?.[0] ?? note.from} ${note.text.split('\n', 1)[0]!.slice(0, SHOWN)}`;
    items.push({ label: t('note-list'), lined: !!items.length, submenu: notes.map((note) => ({ label: line(note), badge: note.sent ? t('note-sent') : null, onclick: () => onShow(note) })) });
    const sent = notes.filter(({ sent }) => sent).map((note) => note.id);
    if (sent.length) items.push({ label: t('note-remove-sent'), onclick: () => void this.#review.act({ do: 'remove', notes: sent }) });
    return items;
  }
}
