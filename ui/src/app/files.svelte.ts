import type { FilesConfig } from '../domain/config.ts';
import { atPath, foldersAbove, inOrder, isWithin, outermost, rowsOf, sameNames, type Listing, type Marks, type Row } from '../domain/files.ts';
import type { Message } from '../domain/translate.ts';
import type { FilesPort } from '../ports/files.ts';
import { lasting } from './lasting.svelte.ts';
import { toMessage } from './to-message.ts';

/** git に聞き直すまで、少なくとも空ける時間（ミリ秒）。エージェントが書き続けている間、聞き続けないように */
const REST = 1500;

/** 1 つのタスクの作業フォルダの、ファイルの木。サイドパネルをしまっても、開いていたフォルダは残る。 */
export class FileTree {
  /** 見えているフォルダ → 中身。一番上は、空の名前 */
  #lists = $state.raw<Record<string, Listing>>({});
  #open = $state.raw<ReadonlySet<string>>(new Set());
  #marks = $state.raw<Marks>({});
  rows: Row[] = $derived.by(() => rowsOf(this.#lists, this.#open, this.#marks, this.#settings()));
  /** 一番上を読めない理由 */
  error = $state.raw<Message | null>(null);
  /** キーボードのある行 */
  current = $state<string | null>(null);
  /** 選んでいる行。いくつもあることがある */
  selected = $state.raw<ReadonlySet<string>>(new Set());
  /** まとめて選ぶときの、起点の行 */
  #anchor: string | null = null;
  readonly #settings: () => FilesConfig;
  readonly #task: number;
  readonly #port: FilesPort;
  /** 頼んだ順に受け取るための列。追い越されると、古い中身に戻ってしまう */
  #turn: Promise<void> = Promise.resolve();
  /** 印が古い */
  #stale = false;
  /** git に聞いている */
  #asking = false;

  constructor(task: number, port: FilesPort, settings: () => FilesConfig) {
    this.#task = task;
    this.#port = port;
    this.#settings = settings;
  }

  /** 行を選ぶ。toggle は、ほかを選んだまま足すか外す。range は、前に選んだ行からの全部 */
  select(path: string, how: 'only' | 'toggle' | 'range' = 'only'): void {
    const paths = this.rows.map((row) => row.path);
    const from = this.#anchor === null ? -1 : paths.indexOf(this.#anchor);
    if (how === 'range' && from >= 0) {
      const to = paths.indexOf(path);
      this.selected = new Set(paths.slice(Math.min(from, to), Math.max(from, to) + 1));
    } else {
      const { selected } = this;
      this.selected = new Set(how !== 'toggle' ? [path] : selected.has(path) ? [...selected].filter((one) => one !== path) : [...selected, path]);
      this.#anchor = path;
    }
    this.current = path;
  }

  /** 選んでいるもののうち、今もあるもの。選んでいるフォルダの中のものは、フォルダに含まれるので除く */
  get chosen(): Row[] {
    const rows = this.rows.filter(({ path, more }) => !more && this.selected.has(path));
    const outer = new Set(outermost(rows.map(({ path }) => path)));
    return rows.filter(({ path }) => outer.has(path));
  }

  /** 途中のフォルダを開き、読み直して、選ぶ（作ったもの・動かしたものを見せる）。 */
  async reveal(paths: string[]): Promise<void> {
    this.#open = new Set([...this.#open, ...paths.flatMap(foldersAbove)]);
    await this.#read(() => [...new Set(paths.map((path) => this.#nearest(path)))]);
    if (!paths.length) return;
    this.selected = new Set(paths);
    this.#anchor = this.current = paths[0];
  }

  /** フォルダを全部閉じる。 */
  collapse(): Promise<void> {
    this.#open = new Set();
    return this.#read(() => []);
  }

  /** まだ一度も読んでいない */
  get empty(): boolean {
    return !this.#lists[''] && !this.error;
  }

  /** 見えているものを、全部読み直す。 */
  load(): Promise<void> {
    void this.#askMarks();
    return this.#read(() => Object.keys({ '': 0, ...this.#lists }));
  }

  /** フォルダの行を開く、開いていれば閉じる。 */
  async toggle({ path, name, open }: Row): Promise<void> {
    // 1 行につながっているフォルダ（src/main/java）は、途中のものも一緒に。中身が増えると、行が分かれる
    const joined = [...foldersAbove(path).filter((folder) => folder.length > path.length - name.length), path];
    this.#open = new Set(open ? [...this.#open].filter((folder) => !joined.includes(folder)) : [...this.#open, ...joined]);
    // 開いたものは、読めたら見えるようになる
    await this.#read(() => []);
  }

  /** 外で変わったもの（FilesPort の watch）に合わせる。 */
  changed(paths: string[] | null): void {
    if (!paths) return void this.load();
    const folders = Object.keys(this.#lists);
    const stale = new Set<string>();
    let seen = false;
    let ignored: { folder: string; prefix: string } | undefined;
    for (const path of paths) {
      // フォルダごと入れ替わった
      for (const folder of folders) if (folder && isWithin(folder, path)) stale.add(folder);
      const folder = this.#nearest(path);
      if (seen && stale.has(folder)) continue;
      // 直下の変更なら、行の中を探す必要はない
      if (path.lastIndexOf('/') > folder.length) {
        // ビルドの結果など、同じ行の中の変更が続く間は、兄弟を探し直さない
        if (ignored?.folder === folder && path.startsWith(ignored.prefix)) continue;
        // 行そのものは除く。兄弟の数だけ末尾に / を足した文字列を作らず、変わったパスの区切りを見る
        const inside = atPath(this.#lists, folder)?.entries.find((entry) => path.startsWith(entry.path) && path[entry.path.length] === '/');
        if (inside?.ignored) {
          ignored = { folder, prefix: `${inside.path}/` };
          continue;
        }
      }
      seen = true;
      if (path !== '.git') stale.add(folder);
    }
    if (stale.size) void this.#read(() => [...stale]);
    if (seen) void this.#askMarks();
  }

  /** path の入っているフォルダのうち、見えているもの。 */
  #nearest(path: string): string {
    return foldersAbove(path).findLast((folder) => atPath(this.#lists, folder)) ?? '';
  }

  /** フォルダを読み直し、開いているのにまだ読んでいないものも読む。 */
  #read(folders: () => string[]): Promise<void> {
    this.#turn = this.#turn.then(async () => {
      try {
        // 開いたものの中や、つながっていた行が分かれた所に、また開いているフォルダが出ることがある
        for (let left = folders(); left.length || (left = this.#unread()).length; left = []) {
          const lists = await this.#port.list(this.#task, left);
          // __proto__ という名前にも代入できるようにする
          const next: Record<string, Listing> = Object.assign(Object.create(null), this.#lists);
          left.forEach((folder, i) => {
            const list = lists[i];
            if (list) next[folder] = { ...list, entries: list.entries.toSorted(inOrder) };
            else {
              delete next[folder];
              this.#open = new Set([...this.#open].filter((one) => one !== folder));
            }
          });
          this.#lists = next;
        }
        // 見えなくなったものは忘れる。残すと、変わったのがどの行の中のことか、分からなくなる
        const shown = new Set(['', ...this.rows.filter(({ open }) => open).map(({ path }) => path)]);
        this.#lists = Object.fromEntries(Object.entries(this.#lists).filter(([folder]) => shown.has(folder)));
        this.error = null;
      } catch (e) {
        this.#lists = {};
        this.error = toMessage(e);
      }
    });
    return this.#turn;
  }

  #unread = (): string[] => this.rows.filter(({ path, folder }) => folder && this.#open.has(path) && !atPath(this.#lists, path)).map(({ path }) => path);

  /** 印を聞く。出ないだけなので、失敗は知らせない。 */
  async #askMarks(): Promise<void> {
    this.#stale = true;
    if (this.#asking) return;
    this.#asking = true;
    // 聞いている間と、空けている間にまた変わったら、もう一度
    while (this.#stale) {
      this.#stale = false;
      this.#marks = sameNames(await this.#port.marks(this.#task).catch(() => ({})));
      await new Promise((done) => setTimeout(done, REST));
    }
    this.#asking = false;
  }
}

/** タスクの作業フォルダの中のファイル。 */
export class Files {
  readonly port: FilesPort;
  readonly #trees = new Map<number, FileTree>();
  /** 変化を受け取るもの */
  readonly #followers = new Set<(paths: string[] | null) => void>();
  #stop: (() => void) | null = null;
  #task: number | null = null;
  readonly #settings: () => FilesConfig;

  constructor(port: FilesPort, settings: () => FilesConfig) {
    this.port = port;
    this.#settings = settings;
  }

  tree(task: number): FileTree {
    const tree = this.#trees.get(task) ?? lasting(() => new FileTree(task, this.port, this.#settings));
    this.#trees.set(task, tree);
    return tree;
  }

  /** 中で変わったものを受け取る（形は FilesPort の watch）。受け取る側がある間だけ見張る。画面に出ているタスクは 1 つなので、見張るのも 1 つ。返した口で外す。 */
  follow(task: number, act: (paths: string[] | null) => void): () => void {
    if (this.#task !== task) {
      this.#stop?.();
      this.#task = task;
      this.#stop = this.port.watch(task, (paths) => this.#followers.forEach((one) => one(paths)));
    }
    this.#followers.add(act);
    return () => {
      this.#followers.delete(act);
      if (this.#followers.size) return;
      this.#stop?.();
      this.#stop = this.#task = null;
    };
  }
}
