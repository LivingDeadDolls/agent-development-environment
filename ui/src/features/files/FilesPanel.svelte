<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { getFiles, getFormat, getPanel, getSearches, getSettings, getTranslate } from '../../app/context.ts';
  import ContextMenu from '../../components/ContextMenu.svelte';
  import type { MenuItem } from '../../components/MenuList.svelte';
  import VirtualRows from '../../components/VirtualRows.svelte';
  import { shownName, type Row } from '../../domain/files.ts';
  import { findTyped } from '../../domain/find-typed.ts';
  import { createDropping } from './dropping.svelte.ts';
  import FileRow from './FileRow.svelte';
  import FileTools from './FileTools.svelte';
  import NameDialog, { type Naming } from './NameDialog.svelte';
  import { createOperations, folderFor } from './operations.ts';

  /** タスクの作業フォルダの、ファイルの一覧。タスクごとに作り直す。 */
  let { task, focused }: { task: number; focused: boolean } = $props();
  const t = getTranslate();
  const format = getFormat();
  const files = getFiles();
  const settings = getSettings();
  const panel = getPanel();
  const searches = getSearches();
  const tree = untrack(() => files.tree(task));
  const operations = untrack(() => createOperations(task, tree));
  /** 1 行の高さ（px）。FileRow の CSS と同じ */
  const HEIGHT = 24;
  const id = $props.id();
  let list = $state<ReturnType<typeof VirtualRows>>();
  let frame: HTMLDivElement;
  /** 右クリックした行。行の無い所なら null */
  let pointed = $state.raw<Row | null>(null);
  let naming = $state.raw<Naming | null>(null);
  const at = $derived(tree.rows.findIndex(({ path }) => path === tree.current));

  /** 押した所の行 */
  const rowAt = (target: EventTarget | null): Row | undefined => tree.rows[Number((target as Element).closest<HTMLElement>('[data-row]')?.dataset.row ?? -1)];
  const dropping = createDropping(tree, operations, () => frame.querySelector<HTMLElement>('[role="tree"]') ?? frame, rowAt);

  onMount(() => {
    void tree.load();
    return files.follow(task, (paths) => tree.changed(paths));
  });
  $effect(() => {
    if (!focused) return;
    list?.focus();
    // 初めて来たときは、一番上から選べるように
    const first = untrack(() => (tree.current === null ? tree.rows[0] : undefined));
    if (first) tree.select(first.path);
  });
  // 作ったもの・動かしたものを選んだときも、見える所へ送る
  $effect(() => {
    if (tree.current !== null) void tick().then(() => at >= 0 && list?.reveal(at));
  });

  const act = (row: Row) => (row.folder ? void tree.toggle(row) : operations.open(row, false));
  const create = (folder: boolean, row?: Row | null) => (naming = { folder, into: folderFor(row) });

  function select(index: number, more: boolean) {
    const row = tree.rows[Math.max(0, Math.min(tree.rows.length - 1, index))];
    if (row) tree.select(row.path, more ? 'range' : 'only');
  }

  /** ⌘ と一緒に押すキー。⌥ か ⇧ があると、文字ではなくキーの場所で見る（⌥C は「ç」になる） */
  const commands: Record<string, () => unknown> = {
    backspace: operations.trash,
    z: operations.undo,
    c: operations.copyItems,
    v: () => operations.paste(folderFor(tree.rows[at])),
    'alt KeyC': () => operations.copyPath(true),
    'alt shift KeyC': () => operations.copyPath(false),
    'shift Period': () => settings.set('files', { hidden: !settings.config.files.hidden }),
  };

  /** 続けて打った文字。間が空いたら、打ち直しとみなす */
  let typed = '';
  let timer = 0;
  function onkeydown(event: KeyboardEvent) {
    const { key, code, metaKey, ctrlKey, altKey, shiftKey } = event;
    if (metaKey && !ctrlKey) {
      const run = commands[altKey || shiftKey ? [altKey && 'alt', shiftKey && 'shift', code].filter(Boolean).join(' ') : key.toLowerCase()];
      if (!run) return;
      event.preventDefault();
      return void run();
    }
    if (metaKey || ctrlKey || altKey) return;
    const row = tree.rows[at];
    const page = list?.page() ?? 1;
    const move = { ArrowDown: 1, ArrowUp: -1, PageDown: page, PageUp: -page, Home: -Infinity, End: Infinity }[key];
    if (move) select(at < 0 ? 0 : at + move, shiftKey);
    else if (key === 'ArrowRight' && row?.folder) {
      if (row.open) select(at + 1, false);
      else void tree.toggle(row);
    } else if (key === 'ArrowLeft' && row) {
      const above = tree.rows.findLastIndex((one, i) => i < at && one.depth < row.depth);
      if (row.open) void tree.toggle(row);
      else if (above >= 0) select(above, false);
    } else if (key === 'Enter' && row && !row.more) act(row);
    else if (key === 'F2' && row && !row.more) naming = { row };
    // 空白は、名前の途中で打ったときだけ文字とみなす
    else if (key.length === 1 && event.keyCode !== 229 && (key !== ' ' || typed)) {
      typed += key;
      clearTimeout(timer);
      timer = window.setTimeout(() => (typed = ''), 700);
      const found = findTyped(
        tree.rows.map(({ name }) => name),
        typed,
        at,
      );
      if (found >= 0) select(found, false);
    } else return;
    event.preventDefault();
  }

  /** そのフォルダの中だけを探す画面に移る */
  function searchIn(folder: string) {
    searches.of(task).change({ folder });
    panel.enter('search');
  }

  function menu(row: Row | null): MenuItem[] {
    const made: MenuItem[] = [
      { label: t('file-new'), lined: !!row, onclick: () => create(false, row) },
      { label: t('folder-new'), onclick: () => create(true, row) },
      { label: t('file-paste'), onclick: () => void operations.paste(folderFor(row)) },
    ];
    if (!row) return made;
    // いくつも選んでいるときは、まとめてできることだけ
    const one: MenuItem[] = [
      ...(row.folder ? [] : [{ label: t('file-open'), onclick: () => operations.open(row, false) }]),
      { label: row.folder ? t('file-open') : t('file-open-outside'), onclick: () => operations.openOutside(row) },
      { label: t('file-reveal'), onclick: () => operations.revealOutside(row) },
      ...(row.folder ? [{ label: t('file-search-in'), onclick: () => searchIn(row.path) }] : []),
      ...made,
      { label: t('file-rename'), lined: true, onclick: () => void (naming = { row }) },
    ];
    return [
      ...(tree.chosen.length > 1 ? [] : one),
      { label: t('file-duplicate'), onclick: () => void operations.duplicate() },
      { label: t('file-trash'), onclick: () => void operations.trash() },
      { label: t('file-copy'), lined: true, onclick: () => void operations.copyItems() },
      { label: t('file-copy-path'), onclick: () => void operations.copyPath(true) },
      { label: t('file-copy-relative'), onclick: () => void operations.copyPath(false) },
    ];
  }
  function oncontextmenu({ target }: MouseEvent) {
    const row = rowAt(target);
    pointed = row && !row.more ? row : null;
    // 選んでいるものの上なら、選んだまま、まとめて操作する
    if (pointed && !tree.selected.has(pointed.path)) tree.select(pointed.path);
  }
  /** ファイルは、1 回押すと仮のタブ、ダブルクリックで残すタブに開く */
  function press(row: Row, { detail, metaKey, shiftKey }: MouseEvent) {
    if (row.more) return;
    if (metaKey || shiftKey) return tree.select(row.path, metaKey ? 'toggle' : 'range');
    tree.select(row.path);
    if (row.folder) void tree.toggle(row);
    else if (detail < 3) operations.open(row, detail < 2);
  }
</script>

<FileTools {task} onCreate={(folder) => create(folder, tree.rows[at])} onCollapse={() => void tree.collapse()} />
<div bind:this={frame} class={['frame', { over: dropping.over === '' }]}>
  {#if tree.error}
    <p role="alert">{format(tree.error.key, tree.error.args)}</p>
  {:else}
    <ContextMenu label={pointed ? t('file-menu', { file: shownName(pointed.name) }) : t('file-tools')} items={menu(pointed)}>
      {#if !tree.empty && !tree.rows.length}
        <p {oncontextmenu}>{t('file-tree-empty')}</p>
      {:else}
        <VirtualRows
          bind:this={list}
          rows={tree.rows}
          height={HEIGHT}
          role="tree"
          tabindex={0}
          aria-label={t('file-tree')}
          aria-multiselectable="true"
          aria-activedescendant={at >= 0 ? `${id}-${at}` : undefined}
          {onkeydown}
          {oncontextmenu}
          onpointerdown={dropping.onpointerdown}
          onpointermove={dropping.onpointermove}
        >
          {#snippet row(one: Row, index: number)}
            <FileRow id={`${id}-${index}`} row={one} {index} current={index === at} selected={tree.selected.has(one.path)} over={one.folder && dropping.over === one.path} onpress={(event) => press(one, event)} />
          {/snippet}
        </VirtualRows>
      {/if}
    </ContextMenu>
  {/if}
</div>
{#if naming}<NameDialog {naming} {operations} onClose={() => (naming = null)} />{/if}

<style>
  .frame {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  /* 一番上のフォルダへ落とすとき */
  .over {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }

  p {
    display: grid;
    flex: 1;
    place-items: center;
    margin: 0;
    padding: var(--space-4);
    color: var(--muted);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    text-align: center;
  }
</style>
