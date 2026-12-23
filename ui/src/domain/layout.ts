/** 1 つのタスクの、タブと分割の並び。変えるのは core で、画面は届いた並びを描く。 */
export interface Layout {
  /** タブ列。1 つのタブが、1 つのグループ */
  groups: Group[];
  /** 前に出ているグループ。タブが 1 つも無いときだけ null */
  active: number | null;
}

/** 1 つのタブで見せる、分割した区画のまとまり。分割していなければ、区画は 1 つ */
export interface Group {
  id: number;
  root: LayoutNode;
  /** 最後に使っていた区画 */
  focused: number;
}

export type LayoutNode = { pane: Pane } | { split: Split };

/** 中身を 1 つ見せる区画。番号は、中のターミナルの番号でもある */
export interface Pane {
  id: number;
  /** 中身の種類 */
  kind: string;
  /** タスクの中の、同じ種類の中での番号 */
  number: number;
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

/** 区画のどの側か */
export type Side = 'left' | 'right' | 'up' | 'down';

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
}

/** 区画の名前の元。コマンドが動いていれば、その名前と、同じ名前の中での番号 */
export type Label = Pick<Running, 'number' | 'command'>;

/** panes は、同じタスクの区画の全部。 */
export function labelOf({ number, command }: Label, panes: Label[]): Label {
  const before = panes.filter((other) => other.command === command && other.number < number);
  return { number: command ? before.length + 1 : number, command };
}

/** 全体を 1 とした位置と大きさ */
export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface Arranged {
  panes: { pane: Pane; at: Rect }[];
  /** 分割の境目。at は 2 つを合わせた範囲 */
  borders: { split: Split; at: Rect }[];
}

/**
 * 区画と境目の位置を、入れ子でない一覧にする。入れ子のまま描くと、分割するたびに区画の親が変わって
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

/** グループの区画。画面の順 */
export const panesOf = (group: Group): Pane[] => arrange(group.root).panes.map(({ pane }) => pane);

/** 1 つの境目だけを動かした並び。 */
export function resized(root: LayoutNode, split: number, ratio: number): LayoutNode {
  if ('pane' in root) return root;
  const [first, second] = root.split.children;
  return { split: { ...root.split, ratio: root.split.id === split ? ratio : root.split.ratio, children: [resized(first, split, ratio), resized(second, split, ratio)] } };
}

/** 端からこの割合までに落とすと、その側に分ける */
const EDGE = 0.25;

/** 区画の中の点（左上を 0、右下を 1 とする）に落としたときの側。真ん中なら null。 */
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
