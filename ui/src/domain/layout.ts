/** 1 つのタスクの、タブと分割の並び。変えるのは core で、画面は届いた並びを描く。 */
export interface Layout {
  /** タブ列の順 */
  groups: Group[];
  /** 前に出ているグループ。タブが 1 つも無いときだけ null */
  active: number | null;
}

/** 一緒に見せる、分割したペインのまとまり。分割していなければ、ペインは 1 つ */
export interface Group {
  id: number;
  root: LayoutNode;
  /** 最後に使っていたペイン */
  focused: number;
}

export type LayoutNode = { pane: Pane } | { split: Split };

/** 中身を 1 つ見せるペイン。番号は、中のターミナルの番号でもある */
export interface Pane {
  id: number;
  /** 中身の種類 */
  kind: string;
  /** タスクの中の、同じ種類の中での番号 */
  number: number;
  /** 何を見せているか（ファイルのパス、URL など）。形は種類が決める */
  data?: unknown;
  /** 利用者が付けた名前。無ければ、中身が決める */
  title?: string;
}

/** これから開くペインの中身。項目の意味は Pane と同じ */
export interface Content {
  kind: string;
  data?: unknown;
}

export interface Split {
  id: number;
  direction: Direction;
  /** 1 つ目の割合 */
  ratio: number;
  children: [LayoutNode, LayoutNode];
}

/** 2 つ目を置く側 */
export type Direction = 'right' | 'down';

/** ペインのどの側か */
export type Side = 'left' | 'right' | 'up' | 'down';

/** 右のサイドパネル。どのタスクでも同じ */
export interface Panel {
  open: boolean;
  /** 幅（px） */
  width: number;
  /** 前に出している中身の名前 */
  view: string;
  /** 中身が覚えておくもの（中身の名前 → 値） */
  data: Record<string, unknown>;
}

/** 動いているターミナル */
export interface Running {
  task: number;
  pane: number;
  /** 名前に付ける番号 */
  number: number;
  /** 中でコマンドが動いている */
  busy: boolean;
  /** そのコマンドの名前 */
  command: string | null;
  /** そのコマンドが付けた題 */
  title: string | null;
}

/** 中で何かが動いているか、状態を知らせているペイン */
export interface Active {
  task: number;
  pane: number;
  command: string | null;
  title: string | null;
  status: Status | null;
  /** 状態の説明 */
  message: string | null;
}

/** ペインの名前の元。コマンドが動いていれば、その題か名前と、同じものの中での番号 */
export type Label = Pick<Running, 'number' | 'command' | 'title'>;

/** プログラムが知らせた状態。blocked は、利用者の答えを待っている */
export type Status = 'working' | 'blocked' | 'done' | 'error';

/** 利用者を待っているものから */
export const URGENT: Status[] = ['blocked', 'error', 'working', 'done'];
/** まとめて 1 つの印にするとき、見せるもの。利用者を待っているものが先。 */
export const mostUrgent = (all: (Status | undefined)[]): Status | null => URGENT.find((status) => all.includes(status)) ?? null;

/** 状態を知らせているペインの、タスクと状態。 */
export const statusesOf = (active: Active[]): [number, Status][] => active.flatMap(({ task, status }): [number, Status][] => (status ? [[task, status]] : []));

/** ペインの状態をタスクごとに 1 つにまとめる。サイドバーでは、開いているタスクの完了とエラーを、ほかのペインの作業中を隠さないように先に除く。 */
export function statusByTask(statuses: [number, Status][], current: number | null = null): ReadonlyMap<number, Status> {
  const result = new Map<number, Status>();
  for (const [task, status] of statuses) {
    if (task === current && (status === 'done' || status === 'error')) continue;
    const previous = result.get(task);
    if (!previous || mostUrgent([previous, status]) === status) result.set(task, status);
  }
  return result;
}

/** 指示 1 つ分の作業。時刻は、1970 年からのミリ秒 */
export interface Run {
  start: number;
  /** 終わった時刻。まだなら null */
  end: number | null;
  /** 完了かエラー。途中で止めたなら null */
  result: Status | null;
  /** プログラムが動き始めてから、何回目か */
  nth: number;
}

/** ペインの中で、前面にあるもの */
export interface Front {
  /** 動いていないか、分からなければ null */
  command: string | null;
  /** そのコマンドが付けた題 */
  title: string | null;
  /** 外（プラグインなど）から、そのコマンドに付けた短い文字（使っているアカウントの名前など） */
  label: string | null;
  /** 同じく、見出しに出すもの（Heading の JSON） */
  info: string | null;
  /** 同じく、していることの短い名前。タブに出す */
  name: string | null;
  /** 最後の作業（指示 1 つ分）。状態を知らせないプログラムなら null */
  run: Run | null;
  status: Status | null;
  /** その説明（何の確認を待っているかなど） */
  message: string | null;
}

/** ターミナルの見出しに出すもの。プラグインが付ける */
export interface Heading {
  /** 今していることの名前（会話の名前など） */
  name?: string;
  /** 右側に、この順で並べる。幅が足りなければ、後ろのものから隠れる */
  items: HeadingItem[];
  /** 乗せたときにだけ出す */
  more: HeadingItem[];
}

/** 値は、文か、時刻（1970 年からの秒）のどれか 1 つ */
export interface HeadingItem {
  title: string;
  /** 見出しには、題を付けずに文だけを出す */
  alone?: boolean;
  text?: string;
  /** この時刻までの残りを出す */
  until?: number;
}

const two = (n: number) => String(n).padStart(2, '0');

/** 画面に出す値。残りの時間は 4:59 の形。 */
export function valueOf({ text, until }: HeadingItem, now: number): string {
  if (text !== undefined) return text;
  const left = Math.max(0, Math.floor((until ?? now) - now));
  return `${Math.floor(left / 60)}:${two(left % 60)}`;
}

/** かかった時間（秒）。45s・1m 05s・1h 05m の形。 */
export function duration(seconds: number): string {
  const all = Math.max(0, Math.floor(seconds));
  const [hours, minutes] = [Math.floor(all / 3600), Math.floor(all / 60) % 60];
  return hours ? `${hours}h ${two(minutes)}m` : minutes ? `${minutes}m ${two(all % 60)}s` : `${all}s`;
}

/**
 * ターミナルの見出しの名前: 自分で付けた名前、していることの名前、エージェントなら、付けた題かその名前。ほかは、付けた題かフォルダ。
 * agent は、動いているエージェントの名前。題のうちフォルダの名前は、していることの名前ではない（Codex は「会話の名前 | フォルダ」）。
 */
export function headingName(own: string | undefined, heading: Heading | null, title: string | null, agent: string | null, folder: string | null): string | null {
  const said = agent === null ? title : title?.split(' | ').filter((part) => part !== folder).join(' | ');
  return own || heading?.name || said || agent || folder;
}

/** 今回の返事は panes の順。並べ替えても、同じペインの表示が変わったかを比べる。 */
export function sameFronts(previous: Record<number, Front>, panes: number[], fronts: Front[]): boolean {
  if (Object.keys(previous).length !== panes.length) return false;
  return panes.every((id, i) => {
    const before = previous[id];
    const now = fronts[i];
    return before && now && before.command === now.command && before.title === now.title && before.label === now.label && before.status === now.status && before.message === now.message && before.info === now.info && before.name === now.name && JSON.stringify(before.run) === JSON.stringify(now.run);
  });
}

/** 開いているタブ 1 つ */
export interface Opened {
  task: number;
  pane: Pane;
  /** そのタスクで使っている */
  used: boolean;
  front: Front;
}

/**
 * ターミナルのタブに出す名前: 自分で付けた名前、エージェントなら、タスクに紐付けたものの番号（label）、していることの短い名前、エージェントの名前（agent）。
 * ほかは、付けた題。会話の名前は、見出しに出す（headingName）。
 */
export const tabName = (own: string | undefined, front: Pick<Front, 'title' | 'name'> | undefined, label: string, agent: string | null): string | null => own || (agent === null ? (front?.title ?? null) : label || front?.name || agent);

/** 動いているものの呼び方。何も動いていなければ null */
export const nameOf = ({ command, title }: Label): string | null => title ?? command;

/** panes は、同じタスクのペインの全部。 */
export function labelOf(label: Label, panes: Label[]): Label {
  const { number, command, title } = label;
  const name = nameOf(label);
  const before = panes.filter((other) => nameOf(other) === name && other.number < number);
  return { number: name ? before.length + 1 : number, command, title };
}

/** 全体を 1 とした位置と大きさ */
export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export const percent = (part: number) => `${part * 100}%`;

export interface Arranged {
  panes: { pane: Pane; at: Rect }[];
  /** 分割の境目。at は 2 つを合わせた範囲 */
  borders: { split: Split; at: Rect }[];
}

/**
 * ペインと境目の位置を、入れ子でない一覧にする。入れ子のまま描くと、分割するたびにペインの親が変わって
 * 中の画面が作り直される（ターミナルが一瞬消える）。
 */
export function arrange(root: LayoutNode, at: Rect = { x: 0, y: 0, width: 1, height: 1 }): Arranged {
  if ('pane' in root) return { panes: [{ pane: root.pane, at }], borders: [] };
  const { split } = root;
  const { direction, ratio, children } = split;
  const [width, height] = [at.width * ratio, at.height * ratio];
  const [first, second]: [Rect, Rect] =
    direction === 'right'
      ? [
          { ...at, width },
          { ...at, x: at.x + width, width: at.width - width },
        ]
      : [
          { ...at, height },
          { ...at, y: at.y + height, height: at.height - height },
        ];
  const [a, b] = [arrange(children[0], first), arrange(children[1], second)];
  return { panes: [...a.panes, ...b.panes], borders: [{ split, at }, ...a.borders, ...b.borders] };
}

/** グループのペイン。画面の順 */
export const panesOf = (group: Group): Pane[] => arrange(group.root).panes.map(({ pane }) => pane);

/** `from` の `side` の側で、隣り合うペイン。いくつか並んでいれば、`from` の真ん中に接しているもの。無ければ undefined */
export function neighbor(panes: Arranged['panes'], from: number, side: Side): number | undefined {
  const here = panes.find(({ pane }) => pane.id === from)?.at;
  if (!here) return;
  const [dx, dy] = { left: [-1, 0], right: [1, 0], up: [0, -1], down: [0, 1] }[side];
  // 真ん中から、境目を少しだけ越えた所
  const [x, y] = [here.x + here.width * (0.5 + 0.501 * dx), here.y + here.height * (0.5 + 0.501 * dy)];
  return panes.find(({ at }) => at.x <= x && x < at.x + at.width && at.y <= y && y < at.y + at.height)?.pane.id;
}

/** 1 つの境目だけを動かした並び。 */
export function resized(root: LayoutNode, split: number, ratio: number): LayoutNode {
  if ('pane' in root) return root;
  const [first, second] = root.split.children;
  return { split: { ...root.split, ratio: root.split.id === split ? ratio : root.split.ratio, children: [resized(first, split, ratio), resized(second, split, ratio)] } };
}

/** 端からこの割合までに落とすと、その側に分ける */
const EDGE = 0.25;

/** ペインの中の点（左上を 0、右下を 1 とする）に落としたときの側。真ん中なら null。 */
export function sideAt(x: number, y: number): Side | null {
  const [nearest, side] = ([[x, 'left'], [1 - x, 'right'], [y, 'up'], [1 - y, 'down']] as [number, Side][]).reduce((a, b) => (b[0] < a[0] ? b : a));
  return nearest < EDGE ? side : null;
}

/** 落としたときに占める所。 */
export function half(at: Rect, side: Side): Rect {
  const [width, height] = [at.width / 2, at.height / 2];
  if (side === 'left') return { ...at, width };
  if (side === 'right') return { ...at, x: at.x + width, width };
  if (side === 'up') return { ...at, height };
  return { ...at, y: at.y + height, height };
}
