<script lang="ts">
  import { getDocuments, getFiles, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Icon from '../../components/Icon.svelte';
  import VirtualRows from '../../components/VirtualRows.svelte';
  import { headingsOf, leveled, shownItems, type OutlineItem } from '../../domain/outline.ts';
  import { viewerOf } from '../../domain/view.ts';

  /** 使っているタブのファイルの、見出しか、関数や型の一覧。押すと、そこへ移る。 */
  let { task, focused }: { task: number; focused: boolean } = $props();
  const t = getTranslate();
  const { port } = getFiles();
  const documents = getDocuments();
  const workspace = getWorkspace();
  /** 1 行の高さ（px） */
  const HEIGHT = 24;
  /** 打つ手が止まってから、読み直すまで（ミリ秒） */
  const PAUSE = 300;
  const id = $props.id();
  const file = $derived(documents.front === null ? null : documents.open(task, documents.front));
  let items = $state.raw<OutlineItem[]>([]);
  let closed = $state.raw<ReadonlySet<number>>(new Set());
  let list = $state<ReturnType<typeof VirtualRows>>();
  let at = $state(-1);
  const rows = $derived(shownItems(items, closed));
  /** カーソルのある所 */
  const here = $derived(rows.findLastIndex(({ line }) => line <= documents.line));

  let last: typeof file = null;
  $effect(() => {
    const own = file;
    void [own?.changes, own?.document];
    let gone = false;
    const read = async () => {
      const text = own?.document?.text == null ? '' : own.text;
      const found = !own || !text ? [] : viewerOf(own.path) === 'markdown' ? headingsOf(text) : leveled(await port.symbols(own.path, text).catch(() => []));
      if (gone) return;
      if (last !== own) closed = new Set();
      [items, last] = [found, own];
    };
    // 別のファイルに移ったら、すぐに
    const timer = setTimeout(() => void read(), last === own ? PAUSE : 0);
    return () => {
      gone = true;
      clearTimeout(timer);
    };
  });
  $effect(() => {
    if (focused) list?.focus();
  });

  function toggle(line: number) {
    const next = new Set(closed);
    if (!next.delete(line)) next.add(line);
    closed = next;
  }
  function go(item: OutlineItem | undefined) {
    if (!item || !file) return;
    void documents.go(task, file.path, { line: item.line, column: item.column }, false).catch((e) => (workspace.error = toMessage(e)));
  }
  function select(index: number) {
    at = Math.max(0, Math.min(rows.length - 1, index));
    list?.reveal(at);
  }
  function onkeydown(event: KeyboardEvent) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const move = { ArrowDown: 1, ArrowUp: -1, Home: -Infinity, End: Infinity }[event.key];
    const row = rows[at];
    if (move) select((at < 0 ? here : at) + move);
    else if ((event.key === 'ArrowLeft' || event.key === 'ArrowRight') && row?.parent) {
      if (closed.has(row.line) === (event.key === 'ArrowRight')) toggle(row.line);
    } else if (event.key === 'Enter') go(row);
    else return;
    event.preventDefault();
  }
</script>

{#if rows.length}
  <VirtualRows bind:this={list} {rows} height={HEIGHT} role="tree" tabindex={0} aria-label={t('panel-outline')} aria-activedescendant={at >= 0 ? `${id}-${at}` : undefined} {onkeydown}>
    {#snippet row(item: (typeof rows)[number], index: number)}
      <div id="{id}-{index}" class={['row', item.kind, { here: index === here, chosen: index === at }]} role="treeitem" aria-level={item.level} aria-selected={index === at} aria-expanded={item.parent ? !closed.has(item.line) : undefined} style:--level={item.level - 1}>
        {#if item.parent}
          <button type="button" class={['arrow', { open: !closed.has(item.line) }]} tabindex="-1" aria-label={t('outline-fold')} onclick={() => toggle(item.line)}><Icon name="chevron-right" size={12} /></button>
        {:else}<span class="arrow"></span>{/if}
        <button type="button" class="name" tabindex="-1" data-tooltip={item.name} onclick={() => ((at = index), go(item))}>{item.name}</button>
      </div>
    {/snippet}
  </VirtualRows>
{:else}
  <p>{file ? t('outline-none') : t('outline-no-file')}</p>
{/if}

<style>
  .row {
    display: flex;
    align-items: center;
    height: 24px;
    padding-inline: calc(var(--space-1) + var(--level) * 12px) var(--space-2);
    font-size: var(--text-m);
  }

  .row:hover {
    background: color-mix(in srgb, var(--raised) 50%, transparent);
  }

  .here {
    background: var(--raised);
  }

  :global([role='tree']:focus) .chosen {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }

  .arrow {
    display: grid;
    flex: none;
    place-items: center;
    width: 18px;
    height: 24px;
    color: var(--muted);
  }

  .open {
    rotate: 90deg;
  }

  .name {
    flex: 1;
    overflow: hidden;
    height: 24px;
    text-align: start;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .function .name {
    color: var(--syntax-function);
  }

  .type .name {
    color: var(--syntax-type);
  }

  .value .name {
    color: var(--syntax-constant);
  }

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
</style>
