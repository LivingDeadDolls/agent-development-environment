import type { ChangedFile } from '../domain/changes.ts';
import { sameScope, type Listing, type Opened, type Patch, type Scope } from '../domain/patch.ts';
import type { Places, Writing } from '../domain/review.ts';
  import type { Message } from '../domain/translate.ts';
import type { ChangesPort } from '../ports/changes.ts';
import type { TaskReview } from './reviews.svelte.ts';
import { toMessage } from './to-message.ts';

/** これより多くの行が変わったものは、押すまで見せない */
const LARGE = 1500;
/** 1 回に頼む差分の数 */
const BATCH = 20;
/** 覚えておく差分の数（タスクと、比べる範囲ごと） */
const KEPT = 12;

const keyOf = ({ area, kind, path }: ChangedFile) => `${area === 'untracked' ? '?' : kind === 'deleted' ? '-' : ''}${path}`;

/** 差分の中の、1 つのファイル。読み直しても、折りたたみと、開いた所は残る。 */
export class FileDiff {
  file = $state.raw() as ChangedFile;
  /** まだ読んでいなければ null */
  patch = $state.raw<Patch | null>(null);
  /** 読めなかった */
  failed = $state(false);
  folded = $state(false);
  /** 大きいものも見せる */
  forced = $state(false);
  /** 隠れている行のうち、開いた所 */
  opened = $state.raw<Opened[]>([]);
  /** 後の側のファイルの行の全部。開くときに読む */
  text = $state.raw<string[] | null>(null);
  /** 大きすぎるなどで、行の全部は読めない。隠れている行は、開けない */
  sealed = $state(false);
  /** 中身が古い。見える所に来たら、読み直す */
  stale = $state(true);
  /** 書いている途中のメモの行と、打った文字。書いている間は、行が動かないように、読み直さない */
  writing = $state.raw<Writing | null>(null);
  words = $state('');
  /** 前に見たときに、確認済みだった */
  viewed = false;

  constructor(file: ChangedFile) {
    this.file = file;
  }

  get key(): string {
    return keyOf(this.file);
  }

  /** 変わった行が多いので、押すまで見せない。 */
  get large(): boolean {
    return !this.forced && (this.file.added ?? 0) + (this.file.deleted ?? 0) > LARGE;
  }
}

/** 1 つの範囲の差分。別のタブに移っても、読んだものと、見ていた所が残る。 */
export class DiffView {
  readonly task: number;
  readonly scope: Scope;
  files = $state.raw<FileDiff[]>([]);
  /** 多すぎて、入っていない数 */
  more = $state(0);
  /** 一覧を読んだ */
  loaded = $state(false);
  error = $state.raw<Message | null>(null);
  /** 見ていた所。画面が置いておく */
  scroll = 0;
  /** メモの、この範囲での行。まだ聞いていないものは、入っていない */
  places = $state.raw<Places>({});
  readonly #port: ChangesPort;
  readonly #spaces: () => boolean;
  #listing = $state.raw<Listing | null>(null);
  #wanted = new Set<FileDiff>();
  /** 読んだときの、空白だけの違いも見せるか */
  #spaced: boolean;
  /** 頼んだものが、全部届くまで。頼んでいなければ null */
  #asking: Promise<void> | null = null;
  /** 頼んだ順に読むための列 */
  #turn: Promise<void> = Promise.resolve();

  constructor(task: number, scope: Scope, port: ChangesPort, spaces: () => boolean) {
    this.task = task;
    this.scope = scope;
    this.#port = port;
    this.#spaces = spaces;
    this.#spaced = spaces();
  }

  /** 変わったファイルを読み直す。touched は、前に読んだ後に書き換えられたもの（リポジトリの一番上から見たパス。git の状態なら .git）。分からなければ null */
  load(touched: ReadonlySet<string> | null): Promise<void> {
    this.#turn = this.#turn.then(async () => {
      // ほかの範囲を見ている間に、見せ方が変わっていた
      if (this.#spaced !== this.#spaces()) this.refresh();
      // コミットの中身は変わらない
      if (this.loaded && this.scope.kind === 'commit') return;
      try {
        const listing = await this.#port.files(this.task, this.scope);
        const moved = !touched || JSON.stringify([listing.from, listing.to]) !== JSON.stringify([this.#listing?.from, this.#listing?.to]) || (touched.has('.git') && [listing.from, listing.to].includes('index'));
        this.#listing = listing;
        const known = new Map(this.files.map((one) => [one.key, one]));
        const files = listing.files.map((file) => {
          const one = known.get(keyOf(file));
          if (!one) return new FileDiff(file);
          if (moved || touches(touched, file.path) || JSON.stringify(one.file) !== JSON.stringify(file)) one.stale = true;
          one.file = file;
          return one;
        });
        // メモを書いている途中に、変更が無くなっても、書いたものを消さない
        this.files = [...files, ...this.files.filter((one) => one.writing && !files.includes(one))];
        this.more = listing.more;
        this.error = null;
      } catch (e) {
        this.error = toMessage(e);
      }
      this.loaded = true;
    });
    return this.#turn;
  }

  /** 全部を読み直させる（見せ方を変えたとき）。 */
  refresh(): void {
    this.#spaced = this.#spaces();
    for (const one of this.files) one.stale = true;
  }

  /** メモの、この範囲での行を聞く。比べているものか、メモが変わるたびに呼ぶ。 */
  async locate(review: TaskReview): Promise<void> {
    const [listing, { notes }] = [this.#listing, review.now];
    if (!listing) return;
    const found = notes.length ? await review.port.places(this.task, listing.from, listing.to).catch(() => null) : {};
    if (found) this.places = Object.fromEntries(notes.map(({ id }) => [id, found[id] ?? null]));
  }

  /** 差分を読む。続けて頼まれたものは、まとめて頼む。 */
  want(one: FileDiff): Promise<void> {
    this.#wanted.add(one);
    this.#asking ??= this.#ask();
    return this.#asking;
  }

  async #ask(): Promise<void> {
    // 同じときに見えたものを待つ
    await Promise.resolve();
    while (this.#wanted.size && this.#listing) {
      const batch = [...this.#wanted].slice(0, BATCH);
      batch.forEach((one) => this.#wanted.delete(one));
      const { from, to } = this.#listing;
      const files = batch.map(({ file }) => file);
      batch.forEach((one) => (one.stale = false));
      const patches = await this.#port.patches(this.task, from, to, files, this.#spaces()).catch(() => files.map(() => null));
      batch.forEach((one, i) => {
        const patch = patches[i] ?? null;
        // 同じなら、描き直させない
        if (patch && patch.version === one.patch?.version) return;
        one.failed = !patch;
        one.patch = patch ?? one.patch;
        one.sealed = false;
        // 開いた所を見せるために読んだ中身も、古くなった
        if (one.text) void this.#read(one);
      });
    }
    this.#wanted.clear();
    this.#asking = null;
  }

  async #read(one: FileDiff): Promise<void> {
    if (!this.#listing) return;
    const text = await this.#port.text(this.task, this.#listing.to, one.file.path).catch(() => null);
    one.sealed = text === null;
    one.text = text === null ? null : (text.endsWith('\n') ? text.slice(0, -1) : text).split('\n');
  }

  /** 隠れている行を開く。from と to は、後の側の行の番号。 */
  async open(one: FileDiff, opened: Opened): Promise<void> {
    if (!one.text) await this.#read(one);
    if (one.text) one.opened = [...one.opened, opened];
  }
}

/** touched に、path か、それが入っているフォルダがあるか（まとめて知らされることがある）。 */
function touches(touched: ReadonlySet<string> | null, from: string): boolean {
  if (!touched) return true;
  // 濁点の分かれた名前は、知らせと git で、書き方が違う
  const path = from.normalize('NFC');
  for (let at = path.length; at > 0; at = path.lastIndexOf('/', at - 1)) if (touched.has(path.slice(0, at))) return true;
  return touched.has('');
}

/** 開いている差分。 */
export class DiffStore {
  readonly #port: ChangesPort;
  readonly #spaces: () => boolean;
  /** 最後に使ったものが、後ろ */
  #views: DiffView[] = [];

  /** spaces は、空白だけの違いも見せるか。 */
  constructor(port: ChangesPort, spaces: () => boolean) {
    this.#port = port;
    this.#spaces = spaces;
  }

  of(task: number, scope: Scope): DiffView {
    const view = this.#views.find((one) => one.task === task && sameScope(one.scope, scope)) ?? new DiffView(task, scope, this.#port, this.#spaces);
    this.#views = [...this.#views.filter((one) => one !== view), view].slice(-KEPT);
    return view;
  }
}
