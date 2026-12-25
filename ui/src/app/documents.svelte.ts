import { isError, type Document, type Draft, type Format } from '../domain/document.ts';
import type { EditorConfig } from '../domain/config.ts';
import type { Message } from '../domain/translate.ts';
import type { FilesPort } from '../ports/files.ts';
import { toMessage } from './to-message.ts';
import { Trail, type Spot } from './trail.ts';

/** 打つ手が止まってから、直しを書き留めるまで（ミリ秒）。アプリが落ちても、これより前のものは残る */
const PAUSE = 300;

/** 整える道具が変えるもの（空白・引用符・区切り）を除いた中身。ほかも変わっていれば、道具のほかに、誰かが書き換えた */
const words = (text: string): string => text.replace(/[\s'"`;,()]/g, '');

/** 開いているファイルを見せている画面。 */
export interface FileView {
  /** 今の中身 */
  text(): string;
  /** 中身を入れ替える。見ている所とカーソルは、できるだけ動かさない */
  replace(text: string): void;
}

/** 開いているファイル 1 つ。別のタブに移って画面が消えても、直しと、見ていた所が残る。 */
export class OpenFile {
  readonly task: number;
  readonly path: string;
  /** ディスクにあるもの。読み終えるまで null */
  document = $state.raw<Document | null>(null);
  /** 読めない・保存できない理由 */
  error = $state.raw<Message | null>(null);
  /** 整えられなかった理由。保存は、済んでいる */
  untidy = $state.raw<Message | null>(null);
  /** 保存していない直しがある */
  dirty = $state(false);
  /** 直している間に、外で書き換えられた（changed）か、消された（gone）。どうするかを選ぶまで、保存しない */
  conflict = $state<'changed' | 'gone' | null>(null);
  /** 見比べている相手。ディスクにあるもの */
  against = $state.raw<string | null>(null);
  /** 前のコミットの中身。変わった所を見せていなければ null */
  committed = $state.raw<string | null>(null);
  /** 差分から開いて、変わった所を最後に見せたとき（FileData の turn） */
  marked = 0;
  /** 中身が変わった回数。text は、読むたびに今のものを返すだけなので、変わったことは、これで知る */
  changes = $state(0);
  /** 画面が置いておくもの（直しの履歴・カーソル・見ていた所） */
  kept: unknown = null;
  /** 最後に動いた先（FileData の turn） */
  turn = 0;
  /** 中のスクリプトを動かしてよい。アプリを開くたびに、選び直す（固まるものを、開き直したときにまた動かさないように） */
  running = $state(false);
  readonly #port: FilesPort;
  readonly #settings: () => EditorConfig;
  readonly #views = new Set<FileView>();
  /** 画面が無い間の中身 */
  #text = '';
  /** 直し始めたときの版。保存するときに渡す */
  #base = '';
  /** 見比べている相手の版 */
  #seen = '';
  #format: Format | null = null;
  #timer = 0;
  #saving = 0;
  /** 読む・保存するを、頼んだ順に行うための列 */
  #turn: Promise<void>;
  /** 道具が整えている間。終わるまで、保存しない・ディスクのものと比べない */
  #tidying: Promise<void> | null = null;

  constructor(task: number, path: string, port: FilesPort, settings: () => EditorConfig) {
    this.task = task;
    this.path = path;
    this.#port = port;
    this.#settings = settings;
    this.#turn = this.#load();
  }

  /** 今の中身。 */
  get text(): string {
    return this.#views.values().next().value?.text() ?? this.#text;
  }

  /** 画面が付いた。返した口で外す。 */
  show(view: FileView): () => void {
    this.#views.add(view);
    return () => {
      this.#text = view.text();
      this.#views.delete(view);
    };
  }

  /** 同じファイルを見せている、ほかの画面。 */
  others = (view: FileView): FileView[] => [...this.#views].filter((one) => one !== view);

  async #load(): Promise<void> {
    const draft = await this.#port.draft(this.task, this.path).catch(() => null);
    try {
      const document = await this.#port.read(this.task, this.path);
      this.#adopt(document);
      if (draft && document.text !== null && draft.text !== document.text) this.#restore(draft, draft.version === document.version ? null : 'changed');
      // 文字として読めなくなっていても（大きくなった、別のものに替わった）、直しは捨てない
      else if (draft && document.text !== null) await this.#forget();
    } catch (e) {
      if (!draft || !isError(e, 'error-file-missing')) return void (this.error = toMessage(e));
      this.document = { text: '', format: draft.format, version: '', size: 0, locked: null };
      this.#restore(draft, 'gone');
    }
  }

  /** 前に書き留めた直しに戻す。 */
  #restore({ text, format, version }: Draft, conflict: OpenFile['conflict']): void {
    this.#text = text;
    this.#format = format;
    this.#base = version;
    this.dirty = true;
    this.changes++;
    this.conflict = conflict;
  }

  /** ディスクのものに、そろえる。 */
  #adopt(document: Document): void {
    this.document = document;
    this.#text = document.text ?? '';
    this.#base = document.version;
    this.#format = document.format;
    this.error = this.conflict = this.against = null;
    this.dirty = false;
    this.changes++;
  }

  /** 画面で直された。 */
  edited(): void {
    this.dirty = true;
    this.changes++;
    clearTimeout(this.#timer);
    this.#timer = window.setTimeout(() => void this.settle(), PAUSE);
    clearTimeout(this.#saving);
    const { autosave, autosave_delay } = this.#settings();
    // 見比べている間は、どちらにするかを決めている途中
    if (autosave && this.against === null) this.#saving = window.setTimeout(() => void this.save(true), autosave_delay);
  }

  /** 文字を直す画面のほかから、中身を直す（表など）。 */
  edit(text: string): void {
    this.#text = text;
    this.#views.forEach((view) => view.replace(text));
    this.edited();
  }

  /** 直しを書き留める。取り消して元の中身に戻っていれば、直していないことにする。 */
  settle(): Promise<void> {
    if (!this.#timer) return this.#turn;
    clearTimeout(this.#timer);
    this.#timer = 0;
    return this.#queue(() => this.#keep());
  }

  async #keep(): Promise<void> {
    if (!this.#format || !this.dirty) return;
    const text = this.text;
    if (text === this.document?.text && this.conflict !== 'gone') {
      this.#base = this.document.version;
      this.conflict = this.against = null;
      this.dirty = false;
      return this.#forget();
    }
    await this.#port.keepDraft(this.task, this.path, { path: this.path, text, format: this.#format, version: this.#base });
  }

  #forget = (): Promise<void> => this.#port.keepDraft(this.task, this.path, null);

  /**
   * 保存する。外で書き換えられていたら、書かずに、どうするかを聞く（conflict）。auto は、打つ手が止まったとき。
   * 自動で保存した後にも、整えられるように、auto でなければ、直しが無くても行う。整え終わるのは待たない。
   */
  save(auto = false): Promise<void> {
    clearTimeout(this.#saving);
    return this.#calmly(async () => {
      if (this.conflict || !this.document || !this.#format || (!this.dirty && (auto || this.document.locked))) return;
      if (!auto && this.#settings().final_newline && !/(^|\n)$/.test(this.text)) {
        this.#replace(`${this.text}\n`);
        this.dirty = true;
      }
      if (this.dirty) await this.#write(this.document, this.#format, this.against === null ? this.#base : this.#seen);
      // 自動の保存では、打っている途中のことがあるので、整えない
      if (!auto && !this.dirty && !this.conflict) this.#tidying = this.#tidy(this.text).finally(() => (this.#tidying = null));
    });
  }

  #replace(text: string): void {
    this.#text = text;
    this.#views.forEach((view) => view.replace(text));
    this.changes++;
  }

  /** 保存したものを、プロジェクトで決めた道具で整える。待つ間も、打てて、書き留めて、閉じられる。 */
  async #tidy(saved: string): Promise<void> {
    let made: Document | null = null;
    let untidy: Message | null = null;
    try {
      made = await this.#port.tidy(this.task, this.path, this.#base);
    } catch (e) {
      untidy = toMessage(e);
    }
    await this.#queue(async () => {
      this.untidy = untidy;
      const typed = this.text !== saved;
      // 直しがあるのに dirty でないのは、保存せずに閉じたとき
      if (made?.text == null || (typed && !this.dirty)) return;
      // 待つ間に打ったものを残すと、同じ間にエージェントが書いたものが消える。どうするかを聞く
      if (typed && words(made.text) !== words(saved)) return this.#look();
      this.document = made;
      this.#base = made.version;
      this.#format = made.format;
      if (!typed && made.text !== saved) this.#replace(made.text);
      await this.#keep();
    });
  }

  async #write(document: Document, format: Format, base: string | null): Promise<void> {
    const text = this.text;
    try {
      const version = await this.#port.save(this.task, this.path, text, format, base);
      this.document = { ...document, text, version };
      this.#base = version;
      this.error = this.conflict = null;
      // 保存している間に打ったものは、残っている
      this.dirty = this.text !== text;
      if (!this.dirty) this.against = null;
    } catch (e) {
      if (isError(e, 'error-file-changed') || isError(e, 'error-file-missing')) await this.#look();
      else this.error = toMessage(e);
    }
  }

  /** ディスクのものが変わっていないか見る。直していなければ、そろえる。 */
  check = (): Promise<void> => this.#calmly(() => this.#look());

  async #look(): Promise<void> {
    if (!this.document) return this.#load();
    let now: Document;
    try {
      now = await this.#port.read(this.task, this.path);
    } catch (e) {
      if (isError(e, 'error-file-missing')) this.conflict = 'gone';
      else this.error = toMessage(e);
      return;
    }
    if (now.version === this.#base && now.locked === this.document.locked) {
      // 消したものが戻ったか、同じ中身に書き戻された
      this.conflict = null;
      return;
    }
    // 見比べている相手のまま
    if (this.against !== null && now.version === this.#seen) return;
    if (!this.dirty || now.text === this.text) {
      const { dirty } = this;
      this.#adopt(now);
      this.#views.forEach((view) => view.replace(this.#text));
      if (dirty) await this.#forget();
      return;
    }
    this.document = now;
    this.against = null;
    this.conflict = 'changed';
  }

  /** 外のものに替えて、直しを捨てる。 */
  reload = (): Promise<void> =>
    this.#queue(async () => {
      this.#adopt(await this.#port.read(this.task, this.path));
      this.#views.forEach((view) => view.replace(this.#text));
      await this.#forget();
    });

  /** 外のものと見比べる。この間の保存は、見比べている外のものを上書きする。自動では保存しない。 */
  compare(): void {
    if (!this.document) return;
    clearTimeout(this.#saving);
    this.#seen = this.document.version;
    this.against = this.document.text;
    this.conflict = null;
  }

  /** 前のコミットから変わった所を見せる、やめる。直して保存するのは、いつもと同じ。 */
  async mark(on: boolean): Promise<void> {
    try {
      this.committed = on ? await this.#port.committed(this.task, this.path) : null;
    } catch (e) {
      this.error = toMessage(e);
    }
  }

  /** 見比べるのをやめる。どうするかは、まだ決めていない。 */
  uncompare(): void {
    this.against = null;
    this.conflict = 'changed';
  }

  /** 外のものを、直しで上書きする。消されていたら、作り直す。 */
  overwrite = (): Promise<void> =>
    this.#queue(async () => {
      if (this.document && this.#format) await this.#write(this.document, this.#format, this.conflict === 'gone' ? null : this.document.version);
    });

  /** 保存せずに閉じた。もう書き留めず、保存もしない（書き留めてあったものは、core が捨てる）。 */
  drop(): void {
    clearTimeout(this.#timer);
    clearTimeout(this.#saving);
    this.#timer = 0;
    this.dirty = false;
  }

  /** 整えている間なら、終わってから行う。直しを書き留めることなど、ほかのことは、その間も進む。 */
  #calmly(act: () => Promise<void>): Promise<void> {
    let waits = null as Promise<void> | null;
    return this.#queue(async () => {
      waits = this.#tidying;
      if (!waits) await act();
    }).then(() => waits?.then(() => this.#calmly(act)));
  }

  #queue(act: () => Promise<void>): Promise<void> {
    this.#turn = this.#turn.then(act).catch((e) => void (this.error = toMessage(e)));
    return this.#turn;
  }
}

/** 開いているファイルの全部。 */
export class Documents {
  /** 使っているペインが見せているファイルのパス。ファイルでなければ null */
  front = $state<string | null>(null);
  /** そのファイルの、カーソルのある行（1 から）。文字の画面を出していなければ 0 */
  line = $state(0);
  readonly #files = new Map<string, OpenFile>();
  /** 直しのあるファイル（タスク → パス）。開き直した後、まだ読んでいないタブにも、印を出すため */
  #drafts = $state.raw<Record<number, string[]>>({});
  readonly #port: FilesPort;
  readonly #settings: () => EditorConfig;

  constructor(port: FilesPort, settings: () => EditorConfig) {
    this.#port = port;
    this.#settings = settings;
  }

  open(task: number, path: string): OpenFile {
    const key = `${task}\n${path}`;
    const file = this.#files.get(key) ?? new OpenFile(task, path, this.#port, this.#settings);
    this.#files.set(key, file);
    return file;
  }

  readonly #trails = new Map<number, Trail>();
  #here = (): Spot | null => (this.front === null ? null : { path: this.front, line: this.line, column: 0 });

  /** 定義や検索の結果へ移る。今いる所には、step で戻れる。 */
  async go(task: number, path: string, place: { line: number; column: number }, preview: boolean): Promise<void> {
    const here = this.#here();
    await this.#port.show(task, path, place, preview);
    if (!here) return;
    const trail = this.#trails.get(task) ?? new Trail();
    this.#trails.set(task, trail);
    trail.leave(here);
  }

  /** 移る前にいた所（-1）か、戻る前にいた所（1）へ。無ければ、何もしない。 */
  async step(task: number, by: 1 | -1): Promise<void> {
    const here = this.#here();
    const spot = here && this.#trails.get(task)?.step(by, here);
    if (spot) await this.#port.show(task, spot.path, spot, false);
  }

  /** 保存していない直しがあるか。 */
  isDirty(task: number, path: string): boolean {
    return this.#files.get(`${task}\n${path}`)?.dirty ?? !!this.#drafts[task]?.includes(path);
  }

  async loadDrafts(task: number): Promise<void> {
    const paths = await this.#port.draftPaths(task).catch(() => []);
    this.#drafts = { ...this.#drafts, [task]: paths };
  }

  #of = (task: number): OpenFile[] => [...this.#files.values()].filter((file) => file.task === task);

  /** 打ったばかりの直しも、書き留め終えるまで待つ。閉じてよいかや、動かしてよいかを core に聞く前に呼ぶ。 */
  async settle(task: number): Promise<void> {
    await Promise.all(this.#of(task).map((file) => file.settle()));
  }

  /** ペインのうち、閉じると直しが失われるファイル。 */
  async unsaved(task: number, panes: number[]): Promise<string[]> {
    await this.settle(task);
    // ディスクがいっぱいで、書き留められていないことがある
    const lost = () => this.#port.unsaved(task, panes, this.#of(task).filter(({ dirty }) => dirty).map(({ path }) => path));
    const files = await lost();
    // 自動で保存するなら、聞く前に保存する。できなかったものだけを聞く
    if (!files.length || !this.#settings().autosave) return files;
    await this.saveAll(task, files);
    return lost();
  }

  /** 保存する。まだ画面に出していないタブのものも。できなかったものがあれば false。 */
  async saveAll(task: number, paths: string[]): Promise<boolean> {
    const files = paths.map((path) => this.open(task, path));
    await Promise.all(files.map((file) => file.save()));
    // 読めなかったファイルは、直しが残っているのに dirty でない
    return files.every((file) => file.document && !file.error && !file.dirty);
  }

  /** 保存せずに閉じた。 */
  drop(task: number, paths: string[]): void {
    for (const file of this.#of(task)) if (paths.includes(file.path)) file.drop();
  }

  /** もうどのタブも見せていないものを忘れる。shown は、見せているパスの全部。 */
  prune(task: number, shown: string[]): void {
    for (const file of this.#of(task)) if (!shown.includes(file.path)) this.#files.delete(`${task}\n${file.path}`);
  }
}
