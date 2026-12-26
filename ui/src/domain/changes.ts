/** 作業フォルダの変更（ソース管理）。項目の詳しい意味は crates/changes */

/** 変更が、どこにあるか。conflicted は、取り込みがぶつかっている */
export type Area = 'conflicted' | 'staged' | 'unstaged' | 'untracked' | 'committed';
export type Kind = 'added' | 'changed' | 'deleted' | 'renamed' | 'copied' | 'retyped';
/** ぶつかったファイルに、片方の側がしたこと */
export type Side = 'added' | 'changed' | 'deleted';

export interface Sides {
  ours: Side;
  theirs: Side;
}

/** 変わったファイル。パスは、リポジトリの一番上から見たもの */
export interface ChangedFile {
  area: Area;
  path: string;
  /** 名前を変える前のパス */
  old: string | null;
  kind: Kind;
  /** 足した行の数。文字のファイルでないか、大きすぎれば null */
  added: number | null;
  deleted: number | null;
  submodule: boolean;
  sides: Sides | null;
}

/** push する先 */
export interface Upstream {
  /** origin/main の形 */
  name: string;
  /** リモートから消えていれば null */
  tip: string | null;
  ahead: number;
  behind: number;
  /** 手元で書き換えたので、取り込んでいないものは、どれも前に自分が持っていたもの */
  rewritten: boolean;
  /** 強制プッシュを確認できるときだけ、手元のブランチと送信先、両方の先端の印 */
  lease: string | null;
}

/** 起点のブランチとの差 */
export interface Base {
  name: string;
  ahead: number;
  behind: number;
}

export type Operation = 'merge' | 'rebase' | 'cherry-pick' | 'revert' | 'bisect';

/** 途中で止まっている操作 */
export interface Doing {
  operation: Operation;
  branch: string | null;
  /** 全部で何個のうちの、何個目か（リベース）。[何個目, 全部] */
  step: [number, number] | null;
}

/** 次にすること */
export type Next = 'commit' | 'commit-all' | 'publish' | 'push' | 'pull' | 'sync';

export interface Changes {
  /** リポジトリの一番上（絶対パス） */
  top: string;
  /** 作業フォルダが、top から見てどこか（末尾は /）。一番上なら空 */
  prefix: string;
  branch: string | null;
  head: string | null;
  upstream: Upstream | null;
  base: Base | null;
  doing: Doing | null;
  files: ChangedFile[];
  /** 多すぎて、入っていない数 */
  more: number;
  /** ステージした中身の印。コミットするときに渡す */
  staged: string;
  remote: boolean;
  next: Next | null;
}

/** 破棄した変更の控え */
export interface Discarded {
  id: string;
  /** 1970 年からのミリ秒 */
  time: number;
  paths: string[];
}

export interface Commit {
  id: string;
  parents: string[];
  author: string;
  /** 1970 年からの秒 */
  time: number;
  subject: string;
}

export interface Branch {
  name: string;
  remote: boolean;
  current: boolean;
  /** ほかの作業ツリーで使っていれば、その場所 */
  elsewhere: string | null;
  /** 1970 年からの秒 */
  time: number;
  subject: string;
}

/** 変更にすること。意味は crates/changes の Act。paths が null なら全部、末尾が / のものはフォルダの中の全部 */
export type ChangeAct =
  | { do: 'stage' | 'unstage' | 'discard'; paths: string[] | null }
  | { do: 'restore'; id: string }
  | { do: 'commit'; message: string; staged: string | null; amend: string | null }
  | { do: 'fetch' | 'pull' | 'push' | 'sync' }
  | { do: 'replace'; tip: string; lease: string }
  | { do: 'switch'; branch: string; remote: boolean }
  | { do: 'branch'; name: string; from: string | null; switch: boolean }
  | { do: 'detach'; commit: string }
  | { do: 'update'; merge: boolean }
  | { do: 'pick'; commit: string; undo: boolean }
  | { do: 'step'; step: 'continue' | 'skip' | 'abort' }
  | { do: 'resolve'; path: string; take: 'ours' | 'theirs' | 'both' | 'now' };

/** 一覧の 1 行。id は、読み直しても同じものを指す */
export type ChangeRow = { id: string; area: Area; open: boolean } & (
  | { type: 'group'; count: number }
  /** path は、末尾が / */
  | { type: 'folder'; path: string; name: string; depth: number }
  | { type: 'file'; file: ChangedFile; name: string; folder: string; depth: number }
);

const names = new Intl.Collator(undefined, { numeric: true });
/** 一覧に並べる順 */
const AREAS: Area[] = ['conflicted', 'staged', 'unstaged', 'untracked', 'committed'];

/** 同じパスか。macOS で付けた名前は、濁点が分かれていることがあり（か + ゛）、git は分けずに返す */
export const samePath = (a: string, b: string): boolean => a.normalize('NFC') === b.normalize('NFC');

/** パスの最後の名前と、入っているフォルダ（無ければ空） */
export function split(path: string): { name: string; folder: string } {
  const at = path.lastIndexOf('/');
  return { name: path.slice(at + 1), folder: path.slice(0, Math.max(at, 0)) };
}

/** フォルダ 1 つ。中身が 1 つのフォルダだけなら、行をつなげる（src/main/java） */
interface Folder {
  folders: Map<string, Folder>;
  files: ChangedFile[];
}

function branchOf(files: ChangedFile[]): Folder {
  const top: Folder = { folders: new Map(), files: [] };
  for (const file of files) {
    let at = top;
    for (const part of file.path.split('/').slice(0, -1)) {
      const next = at.folders.get(part) ?? { folders: new Map(), files: [] };
      at.folders.set(part, next);
      at = next;
    }
    at.files.push(file);
  }
  return top;
}

/** パスに typed を含むもの。大文字と小文字は区別しない */
export function matching(files: ChangedFile[], typed: string): ChangedFile[] {
  const word = typed.trim().toLowerCase();
  return word ? files.filter(({ path, old }) => path.toLowerCase().includes(word) || old?.toLowerCase().includes(word)) : files;
}

/** 変わったファイルを、置き場所ごとの行にする。tree なら、フォルダの木にする。closed は、閉じている行の id。typed を含むものだけにする。 */
export function changeRows(files: ChangedFile[], tree: boolean, closed: ReadonlySet<string>, typed = ''): ChangeRow[] {
  const wanted = matching(files, typed);
  const rows: ChangeRow[] = [];
  const add = (area: Area, folder: Folder, path: string, depth: number) => {
    for (const [first, inner] of [...folder.folders].sort(([a], [b]) => names.compare(a, b))) {
      let [name, at] = [first, inner];
      while (!at.files.length && at.folders.size === 1) {
        const [[next, deeper]] = at.folders;
        [name, at] = [`${name}/${next}`, deeper];
      }
      const own = `${path}${name}/`;
      const id = `${area} ${own}`;
      const open = !closed.has(id);
      rows.push({ type: 'folder', id, area, path: own, name, depth, open });
      if (open) add(area, at, own, depth + 1);
    }
    for (const file of folder.files) rows.push({ type: 'file', id: `${area} ${file.path}`, area, file, ...split(file.path), folder: '', depth, open: false });
  };
  for (const area of AREAS) {
    const own = wanted.filter((file) => file.area === area);
    if (!own.length) continue;
    const open = !closed.has(area);
    rows.push({ type: 'group', id: area, area, count: own.length, open });
    if (!open) continue;
    own.sort((a, b) => names.compare(split(a.path).name, split(b.path).name) || names.compare(a.path, b.path));
    if (tree) add(area, branchOf(own), '', 0);
    else for (const file of own) rows.push({ type: 'file', id: `${area} ${file.path}`, area, file, ...split(file.path), depth: 0, open: false });
  }
  return rows;
}

/** Shift で範囲を広げる。始点が絞り込みや外部の操作で消えていたら、押した行から選び直す。 */
export function extendSelection(rows: ChangeRow[], anchor: string | null, row: ChangeRow) {
  const from = rows.findIndex((one) => one.id === anchor);
  const to = rows.indexOf(row);
  const range = from < 0 ? [row] : rows.slice(Math.min(from, to), Math.max(from, to) + 1);
  return { anchor: from < 0 ? row.id : anchor, selected: new Set(range.filter(({ type }) => type !== 'group').map((one) => one.id)) };
}

/** 一緒に操作できる置き場所 */
const together = (area: Area): Area[] => (area === 'unstaged' || area === 'untracked' ? ['unstaged', 'untracked'] : [area]);

type Item = Exclude<ChangeRow, { type: 'group' }>;

/** 親フォルダと子の行を一緒に選んだときは、親だけで足りる。 */
function selectedItems(row: Item, rows: ChangeRow[], selected: ReadonlySet<string>): Item[] {
  if (!selected.has(row.id)) return [row];
  const areas = together(row.area);
  const items: Item[] = [];
  let parent: Extract<Item, { type: 'folder' }> | undefined;
  for (const one of rows) {
    if (one.type === 'group' || !selected.has(one.id) || !areas.includes(one.area)) continue;
    if (parent && parent.area === one.area && (one.type === 'folder' ? one.path : one.file.path).startsWith(parent.path)) continue;
    if (one.type === 'folder') parent = one;
    items.push(one);
  }
  return items;
}

/** row に対する操作の相手になるファイル。選んでいる行を押したなら、一緒に操作できる、選んでいる行の全部。typed で絞っていれば、当たるものだけ */
export function targetsOf(row: ChangeRow, rows: ChangeRow[], selected: ReadonlySet<string>, files: ChangedFile[], typed: string): ChangedFile[] {
  const wanted = matching(files, typed);
  if (row.type === 'group') return wanted.filter(({ area }) => area === row.area);
  const pressed = selectedItems(row, rows, selected);
  if (pressed.length === 1) {
    const one = pressed[0];
    return wanted.filter(({ area, path }) => area === one.area && (one.type === 'folder' ? path.startsWith(one.path) : path === one.file.path));
  }
  // 深いパスの途中をすべて切り出さず、選んだフォルダと同じ長さで末尾が / の所だけを調べる。
  const paths = new Map<Area, { files: Set<string>; folders: Set<string>; lengths: Set<number> }>();
  for (const one of pressed) {
    let own = paths.get(one.area);
    if (!own) {
      own = { files: new Set(), folders: new Set(), lengths: new Set() };
      paths.set(one.area, own);
    }
    if (one.type === 'folder') {
      own.folders.add(one.path);
      own.lengths.add(one.path.length);
    } else own.files.add(one.file.path);
  }
  return wanted.filter(({ area, path }) => {
    const own = paths.get(area);
    if (!own) return false;
    if (own.files.has(path)) return true;
    for (const length of own.lengths) {
      if (path[length - 1] === '/' && own.folders.has(path.slice(0, length))) return true;
    }
    return false;
  });
}
