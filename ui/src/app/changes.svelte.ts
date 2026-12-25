import type { ChangeAct, ChangedFile, Changes, Inside } from '../domain/changes.ts';
import type { Scope } from '../domain/patch.ts';
import type { Message } from '../domain/translate.ts';
import type { ChangesPort } from '../ports/changes.ts';
import type { Files } from './files.svelte.ts';
import { HistoryView } from './history.svelte.ts';
import { toMessage } from './to-message.ts';

/** git に聞き直すまで、少なくとも空ける時間（ミリ秒）。エージェントが書き続けている間、聞き続けないように */
const REST = 1500;
/** 聞くのにかかった時間の、何倍を空けるか（大きいリポジトリで、機械を占めないように） */
const SHARE = 10;

/** 裏で取ってくる間（ミリ秒） */
const FETCH = 3 * 60 * 1000;
/** 裏で取ってこられなかったとき（つながらない、認証が要るなど）に、次に試すまで（ミリ秒） */
const RETRY = 15 * 60 * 1000;
/** 中のリポジトリを見ているときに、読み直す間隔。並べた worktree の、コミットやステージは、見張りに届かない */
const AGAIN = 5000;

const sleep = (ms: number) => new Promise((done) => setTimeout(done, ms));

/** 1 つのタスクの作業フォルダの変更。サイドパネルをしまっても、打ちかけのメッセージと、閉じた行は残る。 */
export class TaskChanges {
  /** 作業フォルダの中のリポジトリと、見ているもの */
  inside = $state.raw<Inside>({ all: [], chosen: '' });
  /** 今の様子。null は git で管理していない、undefined はまだ読んでいない */
  now = $state.raw<Changes | null | undefined>(undefined);
  /** 起点のブランチと分かれてからの、コミットした分 */
  committed = $state.raw<ChangedFile[]>([]);
  /** committed を読んだときの、先端と起点 */
  #apart: string | null = null;
  /** 読めない理由 */
  error = $state.raw<Message | null>(null);
  /** 読み直した回数。差分の画面は、これに合わせて読み直す */
  round = $state(0);
  /** 前に読んだ後に書き換えられたもの（リポジトリの一番上から見たパス。git の状態なら .git）。分からなければ null */
  touched: ReadonlySet<string> | null = null;
  /** 次に読むまでに、書き換えられたもの */
  #touching: Set<string> | null = null;
  /** 動いている操作。write は、メッセージを書いてもらっている、name は、ブランチの名前を付けてもらっている */
  busy = $state<ChangeAct['do'] | 'write' | 'name' | null>(null);
  /** 最後に頼まれた操作 */
  tried: ChangeAct['do'] | null = null;
  /** 最後の操作が、できなかった理由 */
  failure = $state.raw<Message | null>(null);
  /** 破棄したばかりのもの（控えの番号と、数）。次の操作まで、元に戻すボタンを出す */
  discarded = $state.raw<{ id: string; count: number } | null>(null);
  /** 打ちかけのコミットメッセージ */
  message = $state('');
  /** 最後に書いてもらったメッセージ。直していなければ、もう一度書いてもらえる */
  written = $state('');
  /** 直前のコミットを修正している */
  amending = $state(false);
  /** 途中でやめるように頼まれた */
  #halted = false;
  /** 修正を始めたときのメッセージと、直すコミット */
  #before = '';
  #amended: string | null = null;
  /** 閉じている行。コミットした分は、見たいときだけ開く */
  closed = $state.raw<ReadonlySet<string>>(new Set(['committed']));
  /** 選んでいる行と、キーボードのいる行 */
  selected = $state.raw<ReadonlySet<string>>(new Set());
  current = $state<string | null>(null);
  readonly task: number;
  readonly port: ChangesPort;
  readonly history: HistoryView;
  readonly #files: Files;
  /** 打ちかけのメッセージを、開き直しても残るように保存する */
  readonly #keep: (draft: string) => void;
  /** 見ている画面の数 */
  #shown = 0;
  #stop: (() => void) | null = null;
  /** 今の様子が古い */
  #stale = false;
  #resting = false;
  /** 裏で、次に取ってきてよい時刻 */
  #rest = 0;
  /** 頼んだ順に読むための列。追い越されると、古い様子に戻ってしまう */
  #turn: Promise<void> = Promise.resolve();

  constructor(task: number, port: ChangesPort, files: Files, keep: (draft: string) => void) {
    this.task = task;
    this.port = port;
    this.history = new HistoryView(task, port);
    this.#files = files;
    this.#keep = keep;
  }

  /** 画面に出ている間、外での変化に合わせて読み直す。返した口でやめる。見ていない間は、git を動かさない。 */
  follow = (): (() => void) => {
    if (!this.#shown++) {
      const wake = () => !document.hidden && this.changed();
      const unfollow = this.#files.follow(this.task, (paths) => this.changed(paths));
      const timer = setInterval(() => void this.#fetch(), FETCH);
      document.addEventListener('visibilitychange', wake);
      void this.#fetch();
      this.port.inside(this.task).then((inside) => (this.inside = inside), () => {});
      const again = setInterval(() => this.inside.all.length && wake(), AGAIN);
      this.#stop = () => {
        clearInterval(again);
        unfollow();
        clearInterval(timer);
        document.removeEventListener('visibilitychange', wake);
      };
    }
    this.changed();
    return () => {
      if (--this.#shown) return;
      this.#stop?.();
      this.#stop = null;
    };
  };

  /** 見るリポジトリを替える。 */
  async choose(chosen: string): Promise<void> {
    await this.port.choose(this.task, chosen);
    this.inside = { ...this.inside, chosen };
    // 前のものは、別のリポジトリのこと
    [this.now, this.selected, this.current, this.discarded, this.failure] = [undefined, new Set(), null, null, null];
    this.#touching = null;
    await this.load();
  }

  /** 作業フォルダの中か、git の状態が変わった（paths は、FilesPort の watch が渡すもの）。続けて変わっている間は、間を空けて読む。 */
  changed(paths: string[] | null = null): void {
    this.#stale = true;
    const prefix = this.now?.prefix ?? '';
    // 作業フォルダがリポジトリの一部なら、外の変更も .git として届き、どれが変わったかは分からない
    if (!paths || this.inside.all.length || (prefix && paths.includes('.git'))) this.#touching = null;
    else for (const path of paths) this.#touching?.add(path === '.git' ? path : `${prefix}${path}`.normalize('NFC'));
    if (!this.#resting) void this.#settle();
  }

  /** 裏で取ってくる。新しいものがあれば、git の状態が変わったとして届く。 */
  async #fetch(): Promise<void> {
    if (document.hidden || this.busy || Date.now() < this.#rest) return;
    try {
      await this.port.fetchBehind(this.task);
    } catch (e) {
      // 頼まれた操作のために、途中でやめただけのことがある
      if (toMessage(e).key !== 'error-change-stopped') this.#rest = Date.now() + RETRY;
    }
  }

  async #settle(): Promise<void> {
    this.#resting = true;
    while (this.#stale && this.#shown && !document.hidden) {
      const start = performance.now();
      await this.load();
      await sleep(Math.max(REST, (performance.now() - start) * SHARE));
    }
    this.#resting = false;
  }

  /** すぐに読み直す。 */
  load = (): Promise<void> => {
    this.#stale = false;
    this.#turn = this.#turn.then(async () => {
      const touched = this.#touching;
      this.#touching = new Set();
      try {
        const now = await this.port.read(this.task);
        // 同じなら、描き直させない
        if (JSON.stringify(now) !== JSON.stringify(this.now)) this.now = now;
        await this.#compare(now);
        this.error = null;
      } catch (e) {
        this.error = toMessage(e);
      }
      this.touched = touched;
      this.round++;
    });
    return this.#turn;
  };

  /** コミットした分を読む。先端も起点も同じなら、変わらない。 */
  async #compare(now: Changes | null): Promise<void> {
    const apart = now?.base?.ahead ? [now.head, now.base.name, now.base.ahead, now.base.behind].join(' ') : null;
    if (apart === this.#apart) return;
    const listing = apart === null ? null : await this.port.files(this.task, { kind: 'committed', base: null }).catch(() => null);
    this.committed = listing?.files ?? [];
    this.#apart = apart;
  }

  /** 頼まれたことをする。返すのは、core の返したもの（ChangesPort の act）。できなければ、理由の Message で reject する。 */
  async must(act: ChangeAct): Promise<string | null> {
    // コミットの途中（フックが長いなど）に切り替えると、コミットが別のブランチに入る
    if (this.busy) throw { key: 'error-change-busy' };
    this.busy = this.tried = act.do;
    this.failure = this.discarded = null;
    try {
      return await this.port.act(this.task, act);
    } finally {
      // できなくても、途中まで変わっていることがある
      this.#touching = null;
      await this.load();
      this.busy = null;
    }
  }

  /** 頼まれたことをする。できなければ false で、理由は failure に入る。ほかの操作の途中なら、何もしない。 */
  async act(act: ChangeAct): Promise<string | null | false> {
    if (this.busy) return false;
    try {
      return await this.must(act);
    } catch (e) {
      const failure = toMessage(e);
      if (failure.key !== 'error-change-stopped') this.failure = failure;
      return false;
    }
  }

  /** 書くか名前を付けるかしてもらう。できなければ null で、理由は failure に入る。 */
  async #ask(what: 'write' | 'name', ask: () => Promise<string>): Promise<string | null> {
    if (this.busy) return null;
    this.busy = what;
    this.failure = this.discarded = null;
    try {
      return await ask();
    } catch (e) {
      const failure = toMessage(e);
      if (failure.key !== 'error-change-stopped') this.failure = failure;
      return null;
    } finally {
      this.busy = null;
    }
  }

  /** メッセージを書いてもらい、欄に入れる。待っている間に打ったものがあれば、そちらを残す。入れなければ false。 */
  async write(): Promise<boolean> {
    const before = this.message;
    const written = await this.#ask('write', () => this.port.write(this.task));
    if (written === null || this.message !== before) return false;
    this.message = this.written = written;
    return true;
  }

  /** 動いている操作を、途中でやめる。続けてする操作（ship）は、その先へも進まない。 */
  stop = (): void => {
    this.#halted = true;
    void this.port.stop(this.task);
  };

  async discard(paths: string[]): Promise<void> {
    const id = await this.act({ do: 'discard', paths });
    if (id) this.discarded = { id, count: paths.length };
  }

  /** 破棄したばかりのものを、元に戻す。 */
  async restore(): Promise<void> {
    if (this.discarded) await this.act({ do: 'restore', id: this.discarded.id });
  }

  /** 打ってあるメッセージでコミットする。ステージした分が無ければ、全部（直前のコミットを修正するときは、メッセージだけ）。できなければ false。 */
  async commit(): Promise<boolean> {
    const { now, message, amending } = this;
    if (!now || !message.trim()) return false;
    const done = await this.act({ do: 'commit', message, staged: now.next === 'commit-all' && !amending ? null : now.staged, amend: amending ? this.#amended : null, on: now.branch });
    if (done === false) return false;
    this.amending = false;
    // 待っている間に打ち足したものは、消さない
    if (this.message === message) this.message = '';
    // 待っている間に、欄の無い所へ移っていても
    this.#keep(this.message);
    return true;
  }

  /**
   * コミットして、push する。メッセージが空なら、先に書いてもらう。branch は、先に作って切り替えるブランチ（空なら、メッセージから名前を付ける。null なら、今のブランチのまま）。
   * from は、押したときに見ていたブランチ。待っている間に、ほかの人（エージェントなど）が切り替えていたら、コミットも push もしない。
   * 途中でやめるか失敗したら、そこで止まる（済んだものは残る）。全部できたら true。待っている間に、欄に打ち始めたときも止まる。
   */
  async ship(branch: string | null, from: string): Promise<boolean> {
    this.#halted = false;
    const still = (on: string) => {
      if (this.#halted) return false;
      if (this.now?.branch !== on) this.failure = { key: 'error-change-moved' };
      return this.now?.branch === on;
    };
    if (!still(from) || (!this.message.trim() && !(await this.write()))) return false;
    const { message } = this;
    let on = from;
    if (branch !== null) {
      const name = branch || (await this.#ask('name', () => this.port.branchName(this.task, message.trim().split('\n', 1)[0]!)));
      if (!name || !still(from) || (await this.act({ do: 'branch', name, from: null, switch: true, on: from })) === false) return false;
      on = name;
    }
    if (!still(on) || this.message !== message) return false;
    return (await this.commit()) && !this.#halted && (await this.act({ do: 'push', on })) !== false && !this.#halted;
  }

  /** 直前のコミットの修正を始める。書きかけが無ければ、前のメッセージを入れる。 */
  async amend(): Promise<void> {
    try {
      this.#amended = this.now?.head ?? null;
      this.#before = await this.port.message(this.task, this.#amended ?? 'HEAD');
      this.message ||= this.#before;
      this.amending = true;
    } catch (e) {
      this.failure = toMessage(e);
    }
  }

  /** 修正をやめる。直していなければ、メッセージも消す。 */
  keep(): void {
    this.amending = false;
    if (this.message === this.#before) this.message = '';
  }

  /** 差分のタブを出す。 */
  show(scope: Scope, path: string | null): void {
    void this.port.show(this.task, scope, path).catch((e) => (this.failure = toMessage(e)));
  }

  /** 履歴のタブを出す。 */
  showHistory = (): void => void this.port.showHistory(this.task).catch((e) => (this.failure = toMessage(e)));

  /** 行を閉じる、閉じていれば開く。 */
  toggle(id: string): void {
    this.closed = this.closed.has(id) ? new Set([...this.closed].filter((one) => one !== id)) : new Set([...this.closed, id]);
  }
}

/** タスクの作業フォルダの変更。 */
export class ChangeStore {
  readonly #port: ChangesPort;
  readonly #files: Files;
  readonly #keep: (task: number, draft: string) => void;
  readonly #tasks = new Map<number, TaskChanges>();

  constructor(port: ChangesPort, files: Files, keep: (task: number, draft: string) => void = () => {}) {
    this.#port = port;
    this.#files = files;
    this.#keep = keep;
  }

  of(task: number): TaskChanges {
    const changes = this.#tasks.get(task) ?? new TaskChanges(task, this.#port, this.#files, (draft) => this.#keep(task, draft));
    this.#tasks.set(task, changes);
    return changes;
  }
}
