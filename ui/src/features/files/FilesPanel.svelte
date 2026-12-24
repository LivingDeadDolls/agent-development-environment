<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { getFiles, getFormat, getHost, getTerminals, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import ContextMenu from '../../components/ContextMenu.svelte';
  import type { MenuItem } from '../../components/MenuList.svelte';
  import VirtualRows from '../../components/VirtualRows.svelte';
  import { shownName, type Row } from '../../domain/files.ts';
  import { findTyped } from '../../domain/find-typed.ts';
  import FileRow from './FileRow.svelte';

  /** タスクの作業フォルダの、ファイルの一覧。タスクごとに作り直す。 */
  let { task, focused }: { task: number; focused: boolean } = $props();
  const t = getTranslate();
  const format = getFormat();
  const files = getFiles();
  const host = getHost();
  const terminals = getTerminals();
  const workspace = getWorkspace();
  const tree = untrack(() => files.tree(task));
  /** 1 行の高さ（px）。FileRow の CSS と同じ */
  const HEIGHT = 24;
  const id = $props.id();
  let list = $state<ReturnType<typeof VirtualRows>>();
  /** 右クリックした行 */
  let pointed = $state.raw<Row | null>(null);
  const at = $derived(tree.rows.findIndex(({ path }) => path === tree.current));

  onMount(() => {
    void tree.load();
    return files.follow(task, (paths) => tree.changed(paths));
  });
  $effect(() => {
    if (!focused) return;
    list?.focus();
    // 初めて来たときは、一番上から選べるように
    tree.current ??= tree.rows[0]?.path ?? null;
  });

  const fail = (e: unknown) => void (workspace.error = toMessage(e));
  // ./: 名前が ~ のフォルダを、ホームとみなさないように
  const openOutside = (row: Row) => void terminals.openLink(task, `./${row.path}`).catch(fail);
  /** preview なら、仮のタブで開き、キーボードは一覧に残す（続けて、次のファイルを見られるように） */
  function open({ path }: Row, preview: boolean) {
    if (!preview) workspace.toTerminal();
    void files.port.show(task, path, { line: 0, column: 0 }, preview).catch(fail);
  }
  const act = (row: Row) => (row.folder ? void tree.toggle(row) : open(row, false));

  async function select(index: number) {
    const row = tree.rows[Math.max(0, Math.min(tree.rows.length - 1, index))];
    if (!row) return;
    tree.current = row.path;
    await tick();
    list?.reveal(at);
  }

  /** 続けて打った文字。間が空いたら、打ち直しとみなす */
  let typed = '';
  let timer = 0;
  function onkeydown(event: KeyboardEvent) {
    const row = tree.rows[at];
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const page = list?.page() ?? 1;
    const move = { ArrowDown: 1, ArrowUp: -1, PageDown: page, PageUp: -page, Home: -Infinity, End: Infinity }[event.key];
    if (move) void select(at < 0 ? 0 : at + move);
    else if (event.key === 'ArrowRight' && row?.folder) {
      if (row.open) void select(at + 1);
      else void tree.toggle(row);
    } else if (event.key === 'ArrowLeft' && row) {
      const above = tree.rows.findLastIndex((one, i) => i < at && one.depth < row.depth);
      if (row.open) void tree.toggle(row);
      else if (above >= 0) void select(above);
    } else if (event.key === 'Enter' && row) act(row);
    // 空白は、名前の途中で打ったときだけ文字とみなす
    else if (event.key.length === 1 && event.keyCode !== 229 && (event.key !== ' ' || typed)) {
      typed += event.key;
      clearTimeout(timer);
      timer = window.setTimeout(() => (typed = ''), 700);
      const found = findTyped(
        tree.rows.map(({ name }) => name),
        typed,
        at,
      );
      if (found >= 0) void select(found);
    } else return;
    event.preventDefault();
  }

  const copyPath = async ({ path }: Row) => host.copy(`${await files.port.folder(task)}/${path}`);
  const menu = (row: Row): MenuItem[] => [
    ...(row.folder ? [] : [{ label: t('file-open'), onclick: () => open(row, false) }]),
    { label: row.folder ? t('file-open') : t('file-open-outside'), onclick: () => openOutside(row) },
    { label: t('file-reveal'), onclick: () => void files.port.reveal(task, row.path).catch(fail) },
    { label: t('file-copy-path'), lined: true, onclick: () => void copyPath(row).catch(fail) },
    { label: t('file-copy-relative'), onclick: () => host.copy(row.path) },
  ];
  /** 押した所の行 */
  const rowAt = (target: EventTarget | null) => tree.rows[Number((target as Element).closest<HTMLElement>('[data-row]')?.dataset.row ?? -1)];
  function oncontextmenu(event: MouseEvent) {
    const row = rowAt(event.target);
    // 行の無い所では、メニューを出さない（WebKit のものも）
    if (!row || row.more) {
      event.preventDefault();
      return event.stopPropagation();
    }
    pointed = row;
    tree.current = row.path;
  }
  /** ファイルは、1 回押すと仮のタブ、ダブルクリックで残すタブに開く */
  function press(row: Row, { detail }: MouseEvent) {
    if (row.more) return;
    tree.current = row.path;
    if (row.folder) void tree.toggle(row);
    else if (detail < 3) open(row, detail < 2);
  }
</script>

{#if tree.error}
  <p role="alert">{format(tree.error.key, tree.error.args)}</p>
{:else if !tree.empty && !tree.rows.length}
  <p>{t('file-tree-empty')}</p>
{:else}
  <ContextMenu label={pointed ? t('file-menu', { file: shownName(pointed.name) }) : t('file-tree')} items={pointed ? menu(pointed) : []}>
    <VirtualRows
      bind:this={list}
      rows={tree.rows}
      height={HEIGHT}
      role="tree"
      tabindex={0}
      aria-label={t('file-tree')}
      aria-activedescendant={at >= 0 ? `${id}-${at}` : undefined}
      {onkeydown}
      {oncontextmenu}
    >
      {#snippet row(one: Row, index: number)}
        <FileRow id={`${id}-${index}`} row={one} {index} current={index === at} onpress={(event) => press(one, event)} />
      {/snippet}
    </VirtualRows>
  </ContextMenu>
{/if}

<style>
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
