/** 1 つのタスクの、タブと分割の並び。変えるのは core で、画面は届いた並びを描く。 */
export interface Layout {
  root: LayoutNode | null;
  /** 今使っている区画 */
  focused: number | null;
}

export type LayoutNode = { pane: Pane } | { split: Split };

/** タブの並んだ区画。空にはならない */
export interface Pane {
  id: number;
  tabs: Tab[];
  /** 前に出ているタブ */
  active: number;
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

export interface Tab {
  id: number;
  /** 中身の種類 */
  kind: string;
  /** 同じ種類の中での番号 */
  number: number;
}

/** 動いているターミナル */
export interface Running {
  task: number;
  tab: number;
  /** タブの名前に付ける番号 */
  number: number;
  /** 中でコマンドが動いている */
  busy: boolean;
  /** そのコマンドの名前 */
  command: string | null;
}

/** タブの名前の元。コマンドが動いていれば、その名前と、同じ名前の中での番号 */
export type Label = Pick<Running, 'number' | 'command'>;

/** tabs は、同じタスクのタブの全部。 */
export function labelOf({ number, command }: Label, tabs: Label[]): Label {
  const before = tabs.filter((other) => other.command === command && other.number < number);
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
export function arrange(root: LayoutNode | null, at: Rect = { x: 0, y: 0, width: 1, height: 1 }): Arranged {
  if (!root) return { panes: [], borders: [] };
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

export const panes = (root: LayoutNode | null): Pane[] => arrange(root).panes.map(({ pane }) => pane);

/** 1 つの境目だけを動かした並び。 */
export function resized(root: LayoutNode | null, split: number, ratio: number): LayoutNode | null {
  const move = (node: LayoutNode): LayoutNode => {
    if ('pane' in node) return node;
    const [first, second] = node.split.children;
    return { split: { ...node.split, ratio: node.split.id === split ? ratio : node.split.ratio, children: [move(first), move(second)] } };
  };
  return root && move(root);
}

/** 端からこの割合までに落とすと、その側に分ける */
const EDGE = 0.25;

/** 区画の中の点（左上を 0、右下を 1 とする）に落としたときの側。真ん中なら null。 */
export function sideAt(x: number, y: number): Side | null {
  const [nearest, side] = ([[x, 'left'], [1 - x, 'right'], [y, 'up'], [1 - y, 'down']] as [number, Side][]).reduce((a, b) => (b[0] < a[0] ? b : a));
  return nearest < EDGE ? side : null;
}

/** 落としたときに占める所。 */
export function half(at: Rect, side: Side | null): Rect {
  const [width, height] = [at.width / 2, at.height / 2];
  if (side === 'left') return { ...at, width };
  if (side === 'right') return { ...at, x: at.x + width, width };
  if (side === 'up') return { ...at, height };
  if (side === 'down') return { ...at, y: at.y + height, height };
  return at;
}
