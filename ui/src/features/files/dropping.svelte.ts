import { onMount } from 'svelte';
import { getHost, getSettings } from '../../app/context.ts';
import { elementAt } from '../../app/element-at.ts';
import type { FileTree } from '../../app/files.svelte.ts';
import { isWithin, type Row } from '../../domain/files.ts';
import { folderFor, type Operations } from './operations.ts';

/** 押してから、これだけ動いたらドラッグ（px） */
const FAR = 4;
/** 閉じているフォルダの上で、これだけ待つと開く（ミリ秒） */
const OPEN = 700;
/** 上と下の端のこれだけ内側（px）では、一覧を送る */
const EDGE = 24;

/**
 * 一覧からのドラッグと、一覧へ落とすこと。部品を作るときに呼ぶ。
 * どちらも macOS のドラッグで行う（Finder やほかのアプリとの間でも、同じ動きになる）。一覧から一覧へなら動かし、外からなら写す。
 */
export function createDropping(tree: FileTree, operations: Operations, list: () => HTMLElement, rowAt: (target: EventTarget | null) => Row | undefined) {
  const host = getHost();
  const settings = getSettings();
  /** 落とすと入るフォルダ。一覧の上でなければ null */
  let over = $state<string | null>(null);
  let pressed: { x: number; y: number; row: Row } | null = null;
  /** この一覧から持ち出しているもの（一覧でのパスと、絶対パス） */
  let carried: { paths: string[]; files: string[] } | null = null;

  const folderAt = (x: number, y: number): string | null => {
    const at = elementAt(settings, x, y);
    return at && list().contains(at) ? folderFor(rowAt(at)) : null;
  };

  onMount(() => {
    const stops = [
      host.onDrag((at) => {
        over = at && folderAt(at.x, at.y);
        if (over === null || !at) return;
        const box = list().getBoundingClientRect();
        const y = at.y / (settings.config.appearance.zoom / 100);
        list().scrollTop += y < box.top + EDGE ? -EDGE : y > box.bottom - EDGE ? EDGE : 0;
      }),
      host.onDrop((files, x, y) => {
        const folder = folderAt(x, y);
        over = null;
        if (folder === null || !files.length) return;
        // 同じものかは、名前の書き方（濁点が分かれているか）をそろえて比べる
        const same = (all: string[]) => all.join('\n').normalize();
        if (!carried || same(carried.files) !== same(files)) return void operations.copy(files, folder);
        // 自分の中へは動かせない
        if (!carried.paths.some((path) => isWithin(folder, path))) void operations.shift(carried.paths, folder);
      }),
    ];
    return () => stops.forEach((stop) => stop());
  });
  $effect(() => {
    const closed = tree.rows.find(({ path, folder, open }) => path === over && folder && !open);
    if (!closed) return;
    const timer = setTimeout(() => void tree.toggle(closed), OPEN);
    return () => clearTimeout(timer);
  });

  return {
    get over() {
      return over;
    },
    onpointerdown({ button, clientX: x, clientY: y, target }: PointerEvent) {
      const row = rowAt(target);
      pressed = button === 0 && row && !row.more ? { x, y, row } : null;
    },
    async onpointermove({ buttons, clientX, clientY }: PointerEvent) {
      if (!pressed || !(buttons & 1)) return void (pressed = null);
      if (Math.hypot(clientX - pressed.x, clientY - pressed.y) < FAR) return;
      const { path } = pressed.row;
      pressed = null;
      if (!tree.selected.has(path)) tree.select(path);
      const paths = tree.chosen.map((row) => row.path);
      const files = await operations.absolute(paths).catch(() => []);
      if (!files.length) return;
      carried = { paths, files };
      host.dragFiles(files);
    },
  };
}
