<script lang="ts">
  import { tick } from 'svelte';
  import type { TaskChanges } from '../../app/changes.svelte.ts';
  import { getFiles, getHost, getTerminals, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import ContextMenu from '../../components/ContextMenu.svelte';
  import type { MenuItem } from '../../components/MenuList.svelte';
  import VirtualRows from '../../components/VirtualRows.svelte';
  import { changeRows, matching, pathOf, type Changes, type ChangeRow } from '../../domain/changes.ts';
  import { shownName } from '../../domain/files.ts';
  import Row from './ChangeRow.svelte';

  /** 変わったファイルの一覧。tree なら、フォルダの木にする。typed は、絞り込む文字。 */
  interface Props {
    changes: TaskChanges;
    now: Changes;
    tree: boolean;
    typed: string;
    focused: boolean;
    /** 破棄してよいかを確かめる。paths が null なら全部 */
    onDiscard: (paths: string[] | null, files: Changes['files']) => void;
  }
  let { changes, now, tree, typed, focused, onDiscard }: Props = $props();
  const t = getTranslate();
  const files = getFiles();
  const host = getHost();
  const terminals = getTerminals();
  const workspace = getWorkspace();
  /** 1 行の高さ（px）。ChangeRow の CSS と同じ */
  const HEIGHT = 24;
  const id = $props.id();
  let list = $state<ReturnType<typeof VirtualRows>>();
  let pointed = $state.raw<ChangeRow | null>(null);
  const rows = $derived(changeRows(now.files, tree, changes.closed, typed));
  const at = $derived(rows.findIndex((row) => row.id === changes.current));
  /** 続けて選ぶときの、始まりの行 */
  let anchor: string | null = null;

  $effect(() => {
    if (!focused) return;
    list?.focus();
    if (at < 0) changes.current = rows[0]?.id ?? null;
  });

  const fail = (e: unknown) => void (workspace.error = toMessage(e));

  function select(row: ChangeRow) {
    changes.current = anchor = row.id;
    changes.selected = new Set([row.id]);
  }

  /** 操作する行。選んでいるものの中を押したなら、同じ置き場所の、選んでいるもの全部 */
  function targets(row: ChangeRow): ChangeRow[] {
    if (row.type === 'group' || !changes.selected.has(row.id)) return [row];
    const areas = row.area === 'staged' ? ['staged'] : ['unstaged', 'untracked'];
    return rows.filter((one) => one.type !== 'group' && changes.selected.has(one.id) && areas.includes(one.area));
  }

  /** 見出しなら、その置き場所の全部。絞り込んでいる間は、当たるものだけ */
  function pathsOf(row: ChangeRow): string[] {
    if (row.type !== 'group') return targets(row).map((one) => pathOf(one)!);
    return matching(now.files, typed).filter(({ area }) => area === row.area).map(({ path }) => path);
  }

  function stage(row: ChangeRow) {
    void changes.act({ do: row.area === 'staged' ? 'unstage' : 'stage', paths: pathsOf(row) });
  }

  function discard(row: ChangeRow) {
    const paths = pathsOf(row);
    const chosen = now.files.filter(({ area, path }) => (area === 'unstaged' || area === 'untracked') && paths.some((one) => one === path || (one.endsWith('/') && path.startsWith(one))));
    onDiscard(paths, chosen);
  }

  /** 差分を見せる。ステージした分があるときは、それと分けて見せる */
  function show(row: ChangeRow) {
    if (row.type !== 'file') return changes.toggle(row.id);
    const divided = now.files.some(({ area }) => area === 'staged');
    changes.show({ kind: row.area === 'staged' ? 'staged' : divided ? 'unstaged' : 'uncommitted' }, row.file.path);
  }

  /** 作業フォルダから見たパス。作業フォルダの外にあるものは、絶対パス */
  const place = (path: string) => (path.startsWith(now.prefix) ? path.slice(now.prefix.length) : `${now.top}/${path}`);
  const openFile = (path: string) => void terminals.openLink(changes.task, path.startsWith(now.prefix) ? `./${place(path)}` : place(path)).catch(fail);

  /** 始まりの行から、この行までを選ぶ。 */
  function extend(row: ChangeRow) {
    const from = rows.findIndex((one) => one.id === (anchor ?? row.id));
    const to = rows.indexOf(row);
    const between = rows.slice(Math.max(0, Math.min(from, to)), Math.max(from, to) + 1);
    changes.selected = new Set(between.filter(({ type }) => type !== 'group').map((one) => one.id));
    changes.current = row.id;
  }

  function press(row: ChangeRow, event: MouseEvent) {
    if (event.shiftKey) return extend(row);
    if (!event.metaKey || row.type === 'group') {
      select(row);
      return show(row);
    }
    const { selected } = changes;
    changes.selected = selected.has(row.id) ? new Set([...selected].filter((one) => one !== row.id)) : new Set([...selected, row.id]);
    changes.current = anchor = row.id;
  }

  async function move(index: number, extending: boolean) {
    const row = rows[Math.max(0, Math.min(rows.length - 1, index))];
    if (!row) return;
    if (extending) extend(row);
    else select(row);
    await tick();
    list?.reveal(at);
  }

  function onkeydown(event: KeyboardEvent) {
    const row = rows[at];
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const page = list?.page() ?? 1;
    const step = { ArrowDown: 1, ArrowUp: -1, PageDown: page, PageUp: -page, Home: -Infinity, End: Infinity }[event.key];
    if (step) void move(at < 0 ? 0 : at + step, event.shiftKey);
    else if (!row) return;
    else if (event.key === 'ArrowRight' && row.type !== 'file') {
      if (row.open) void move(at + 1, false);
      else changes.toggle(row.id);
    } else if (event.key === 'ArrowLeft') {
      if (row.open) changes.toggle(row.id);
      else void move(rows.findLastIndex((above, i) => i < at && (above.type === 'group' || (above.type === 'folder' && row.type !== 'group' && above.depth < row.depth))), false);
    } else if (event.key === 'Enter') show(row);
    // 空白で、ステージする・外す
    else if (event.key === ' ' && row.area !== 'conflicted') stage(row);
    else return;
    event.preventDefault();
  }

  function menu(row: ChangeRow): MenuItem[] {
    const only = row.type === 'file' && targets(row).length === 1 ? row.file : null;
    const items: MenuItem[] = [];
    if (only) {
      items.push({ label: t('change-open'), onclick: () => show(row) });
      if (only.kind !== 'deleted' && !only.submodule) items.push({ label: t('change-open-file'), onclick: () => openFile(only.path) });
    }
    if (row.area === 'staged') items.push({ label: t('change-unstage'), lined: !!items.length, onclick: () => stage(row) });
    else if (only && row.area === 'conflicted') {
      const { path } = only;
      const take = (label: string, take: 'ours' | 'theirs' | 'both' | 'now', lined = false): MenuItem => ({ label, lined, onclick: () => void changes.act({ do: 'resolve', path, take }) });
      // リベースでは、git の言う ours が取り込み先で、theirs が自分のコミット
      const rebasing = now.doing?.operation === 'rebase';
      items.push(take(rebasing ? t('change-take-onto') : t('change-take-current'), 'ours', true), take(rebasing ? t('change-take-own') : t('change-take-incoming'), 'theirs'));
      if (only.sides?.ours !== 'deleted' && only.sides?.theirs !== 'deleted') items.push(take(t('change-take-both'), 'both'));
      items.push(take(t('change-resolve'), 'now', true));
    } else if (row.area !== 'conflicted') {
      items.push({ label: t('change-stage'), lined: !!items.length, onclick: () => stage(row) });
      if (!only?.submodule) items.push({ label: t('change-discard'), onclick: () => discard(row) });
    }
    if (only) {
      items.push({ label: t('file-reveal'), lined: true, onclick: () => void files.port.reveal(changes.task, place(only.path)).catch(fail) });
      items.push({ label: t('file-copy-path'), onclick: () => host.copy(`${now.top}/${only.path}`) });
      items.push({ label: t('file-copy-relative'), onclick: () => host.copy(only.path) });
    }
    return items;
  }

  function oncontextmenu(event: MouseEvent) {
    const row = rows[Number((event.target as Element).closest<HTMLElement>('[data-row]')?.dataset.row ?? -1)];
    // 行の無い所では、メニューを出さない（WebKit のものも）
    if (!row || !menu(row).length) {
      event.preventDefault();
      return event.stopPropagation();
    }
    pointed = row;
    if (!changes.selected.has(row.id)) select(row);
  }
</script>

{#if rows.length}
  <ContextMenu label={pointed && pointed.type !== 'group' ? t('file-menu', { file: shownName(pointed.name) }) : t('change-list')} items={pointed ? menu(pointed) : []}>
    <VirtualRows
      bind:this={list}
      {rows}
      height={HEIGHT}
      role="tree"
      tabindex={0}
      aria-label={t('change-list')}
      aria-multiselectable="true"
      aria-activedescendant={at >= 0 ? `${id}-${at}` : undefined}
      {onkeydown}
      {oncontextmenu}
    >
      {#snippet row(one: ChangeRow, index: number)}
        <Row
          id={`${id}-${index}`}
          row={one}
          {index}
          current={index === at}
          selected={changes.selected.has(one.id)}
          disabled={!!changes.busy}
          onpress={(event) => press(one, event)}
          onStage={() => (one.area === 'conflicted' && one.type === 'file' ? void changes.act({ do: 'resolve', path: one.file.path, take: 'now' }) : stage(one))}
          onDiscard={() => discard(one)}
        />
      {/snippet}
    </VirtualRows>
  </ContextMenu>
  {#if now.more}<p class="more">{t('file-tree-more', { count: now.more })}</p>{/if}
{:else}
  <p>{typed ? t('change-filter-none') : t('change-none')}</p>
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
    text-align: center;
  }

  .more {
    flex: none;
    padding: var(--space-2);
  }
</style>
