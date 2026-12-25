import type { SuggestRow } from '../../components/SuggestList.svelte';
import type { Listed } from '../../domain/chat.ts';
import { shownName } from '../../domain/files.ts';
import { search } from '../../domain/search.ts';
import { foldersOf, mentionOf, triggerAt, type Command, type Trigger } from '../../domain/draft.ts';

/** 候補 1 つ。text は、選ぶと入る文字 */
export interface Suggestion extends SuggestRow {
  text: string;
  /** フォルダ。選んだ後も、続けて中のものを出す */
  deeper: boolean;
  /** ほかの会話なら、その番号。文字を入れる代わりに、読み方を書いたものを付ける */
  chat?: number;
}

/** ファイルを名前で探す口。 */
export interface FileFinder {
  /** fresh は、出し始めた最初の 1 回だけ。more なら、少し待ってもう一度聞くと、増えることがある */
  find(query: string, fresh: boolean): Promise<{ paths: string[]; more: boolean }>;
  /** 候補を閉じた */
  close(): void;
}

/** ファイルを集めている間、聞き直すまで（ミリ秒） */
const AGAIN = 300;
/** 並べる数。フォルダは、そのうちの初めのほうだけ */
const MOST = 100;
const FOLDERS = 3;
const CHATS = 3;

/** 入力欄の、`@` と `/` の候補。 */
export class Suggestions {
  /** 空なら、出していない */
  rows = $state.raw<Suggestion[]>([]);
  at = $state(0);
  kind = $state.raw<Trigger['kind']>('file');
  #trigger: Trigger | null = null;
  /** Escape で閉じた所。同じ所で打ち続けている間は、また出さない */
  #dismissed: number | null = null;
  #turn = 0;
  readonly #commands: () => Command[];
  readonly #files: FileFinder;
  readonly #others: () => Promise<Listed[]>;
  /** 出し始めたときに読んだ、ほかの会話 */
  #chats: Promise<Listed[]> = Promise.resolve([]);

  constructor(commands: () => Command[], files: FileFinder, others: () => Promise<Listed[]> = async () => []) {
    this.#commands = commands;
    this.#files = files;
    this.#others = others;
  }

  /** 今打っている所で、出し直す。 */
  refresh(): void {
    if (this.#trigger?.kind === 'command' && this.#dismissed === null) this.#show(this.#trigger, commandRows(this.#commands(), this.#trigger.query));
  }

  /** 打つたびに呼ぶ。caret は、文字を選んでいれば null。`/` を打ったら true（候補が、まだ届いていないことがある）。 */
  look(text: string, caret: number | null): boolean {
    const trigger = caret === null ? null : triggerAt(text, caret);
    const fresh = trigger?.from !== this.#trigger?.from;
    const mine = ++this.#turn;
    if (fresh) this.#release();
    this.#trigger = trigger;
    if (trigger?.from !== this.#dismissed) this.#dismissed = null;
    if (!trigger || this.#dismissed !== null) this.rows = [];
    else if (trigger.kind === 'command') this.#show(trigger, commandRows(this.#commands(), trigger.query));
    else void this.#ask(trigger, fresh, mine);
    return trigger?.kind === 'command';
  }

  async #ask(trigger: Trigger, fresh: boolean, mine: number): Promise<void> {
    // 探せなくても、打つのは続けられる
    this.#finding = true;
    if (fresh) this.#chats = this.#others().catch(() => []);
    const { paths, more } = await this.#files.find(trigger.query, fresh).catch(() => ({ paths: [], more: false }));
    // 待つ間に、続きを打った
    if (mine !== this.#turn) return;
    const chats = chatRows(await this.#chats, trigger.query).slice(0, CHATS);
    if (mine !== this.#turn) return;
    const folders = foldersOf(paths, trigger.query).slice(0, FOLDERS);
    const own = [...folders.map((path) => fileRow(path, true)), ...paths.map((path) => fileRow(path, false))];
    // 会話は後ろ。前に出すと、ファイルの名前を打って Enter を押したときに、代わりに会話が付く
    this.#show(trigger, [...own.slice(0, MOST - chats.length), ...chats]);
    if (more) setTimeout(() => mine === this.#turn && void this.#ask(trigger, false, mine), AGAIN);
  }

  #show(trigger: Trigger, rows: Suggestion[]): void {
    // 後から増えただけなら、選んでいる行を動かさない
    const same = rows.findIndex(({ id }) => id === this.rows[this.at]?.id);
    this.at = this.#query === trigger.query ? Math.max(0, same) : 0;
    this.#query = trigger.query;
    this.kind = trigger.kind;
    this.rows = rows.slice(0, MOST);
  }
  /** rows は、何を打ったときのものか */
  #query = '';

  move(step: number): void {
    this.at = (this.at + step + this.rows.length) % this.rows.length;
  }

  /** 選んだものを、どこに入れるか。 */
  pick(row: Suggestion): { from: number; to: number; text: string } | null {
    return this.#trigger && { from: this.#trigger.from, to: this.#trigger.to, text: row.text };
  }

  /** 選んでいるものを、もう全部打ってある */
  isTyped = (text: string): boolean => !!this.#trigger && this.rows[this.at]?.text === text.slice(this.#trigger.from, this.#trigger.to);

  /** 探すために集めた名前を、手放してもらう。 */
  #release(): void {
    if (this.#finding) this.#files.close();
    this.#finding = false;
  }
  #finding = false;

  close(): void {
    this.#release();
    this.#turn++;
    this.#trigger = this.#dismissed = null;
    this.rows = [];
  }

  dismiss(): void {
    this.#dismissed = this.#trigger?.from ?? null;
    this.#turn++;
    this.rows = [];
  }
}

/** 名前に query の入ったもの。それで始まるものが先。説明や似た名前で当てると、一覧に無いコマンドを打ったときに、別のものに替わってしまう */
function commandRows(commands: Command[], query: string): Suggestion[] {
  const at = ({ name }: Command) => name.toLowerCase().indexOf(query.toLowerCase());
  const found = commands.filter((one) => at(one) >= 0).toSorted((a, b) => Number(at(a) > 0) - Number(at(b) > 0));
  return found.map(({ name, detail, hint }) => ({ id: name, label: `/${name}`, detail: [hint, detail].filter(Boolean).join(' — '), icon: 'command', text: `/${name}`, deeper: false }));
}

/** 題に query の入った会話。新しいものが先 */
function chatRows(chats: Listed[], query: string): Suggestion[] {
  const sorted = chats.toSorted((a, b) => b.updated - a.updated).map((one) => ({ ...one, label: one.title }));
  const found = query ? search(sorted, query).map(({ item }) => item) : sorted;
  return found.map(({ chat, title }) => ({ id: `chat:${chat}`, label: title, detail: '', icon: 'chat', text: '', deeper: false, chat }));
}

function fileRow(path: string, folder: boolean): Suggestion {
  const name = path.slice(path.lastIndexOf('/') + 1);
  const above = path.slice(0, Math.max(0, path.length - name.length - 1));
  return { id: folder ? `${path}/` : path, label: shownName(folder ? `${name}/` : name), detail: shownName(above), icon: folder ? 'folder' : 'file', text: mentionOf(folder ? `${path}/` : path), deeper: folder };
}
