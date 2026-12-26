<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { getFiles, getFormat, getHost, getSearches, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import IconButton from '../../components/IconButton.svelte';
  import Spinner from '../../components/Spinner.svelte';
  import SearchField from '../../components/SearchField.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import Toggle from '../../components/Toggle.svelte';
  import VirtualRows from '../../components/VirtualRows.svelte';
  import type { ResultRow as Row } from '../../domain/find.ts';
  import ResultRow from './ResultRow.svelte';

  /** タスクの作業フォルダの、ファイルの中身を探す。タスクごとに作り直す（結果は Searches に残る）。 */
  let { task, focused }: { task: number; focused: boolean } = $props();
  const t = getTranslate();
  const format = getFormat();
  const files = getFiles();
  const workspace = getWorkspace();
  const host = getHost();
  const search = untrack(() => getSearches().of(task));
  /** 1 行の高さ（px）。ResultRow の CSS と同じ */
  const HEIGHT = 24;
  const id = $props.id();
  let form: HTMLFormElement;
  let list = $state<ReturnType<typeof VirtualRows>>();
  const { query } = search;
  /** 絞り込みの欄を出しているか。何か書いてあれば、閉じて見えなくしない */
  let narrowing = $state(untrack(() => !!(query.include || query.exclude || query.ignored)));

  /** 検索の欄へ。前の語は、打てば置き換わるように選ぶ */
  function start() {
    const input = form.querySelector('input');
    input?.focus();
    input?.select();
  }
  $effect(() => {
    if (focused) start();
  });
  // もう出しているときの「すべてのファイルから検索」。最初に出すときは、上で受け取る
  onMount(() => host.onMenu((command) => command === 'panel-search' && !document.querySelector('dialog[open]') && start()));

  /** preview なら、仮のタブで開き、キーボードは結果に残す（続けて、次のものを見られるように） */
  function open(row: Row | undefined, preview: boolean) {
    if (!row) return;
    if (row.kind === 'names' || row.kind === 'file') return search.toggle(row.path);
    if (!preview) workspace.toTerminal();
    const { line, column } = row.kind === 'hit' ? row.hit : { line: 0, column: 0 };
    void files.port.show(task, row.path, { line, column }, preview).catch((e) => (workspace.error = toMessage(e)));
  }
  function select(index: number) {
    search.current = Math.max(0, Math.min(search.rows.length - 1, index));
    list?.reveal(search.current);
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const { current, rows } = search;
    const row = rows[current];
    const page = list?.page() ?? 1;
    const move = { ArrowDown: 1, ArrowUp: -1, PageDown: page, PageUp: -page, Home: -Infinity, End: Infinity }[event.key];
    const closes = row && 'open' in row && { ArrowRight: !row.open, ArrowLeft: row.open }[event.key];
    if (move) select(current + move);
    else if (closes) search.toggle(row.path);
    else if (event.key === 'ArrowLeft') select(rows.findLastIndex((one, i) => i < current && 'open' in one));
    else if (event.key === 'Enter') open(row, false);
    // 続けて見られるように、仮のタブで開く
    else if (event.key === ' ') open(row, true);
    else return;
    event.preventDefault();
  }
  /** 欄から、下のキーで結果へ */
  function down(event: KeyboardEvent) {
    if (event.key !== 'ArrowDown' || event.isComposing || !search.rows.length) return;
    event.preventDefault();
    list?.focus();
    select(Math.max(0, search.current));
  }
</script>

<!-- Enter は form の送信で受ける（日本語の変換を確定する Enter では送信されない） -->
<form
  bind:this={form}
  role="search"
  onsubmit={(event) => {
    event.preventDefault();
    void search.run();
  }}
>
  <div class="line">
    <SearchField label={t('search-contents')} bind:value={() => query.text, (text) => search.change({ text })} onkeydown={down} />
    <!-- 送信のボタンが無い form では、欄が 2 つになると、Enter で送信されない -->
    <button type="submit" hidden aria-label={t('search-contents')}></button>
  </div>
  <div class="line">
    <Toggle text="Aa" label={t('find-case')} bind:on={() => query.exact, (exact) => search.change({ exact })} />
    <Toggle text="ab|" label={t('find-word')} bind:on={() => query.word, (word) => search.change({ word })} />
    <Toggle text=".*" label={t('find-regex')} bind:on={() => query.regex, (regex) => search.change({ regex })} />
    <span class="count" role="status">
      {#if search.running && !search.error}<Spinner size={11} />{/if}
      {#if search.error}{:else if search.count.lines}{t('search-count', search.count)}{:else if search.running}{t('search-running')}{:else if search.done && !search.rows.length}{t('find-none')}{/if}
    </span>
    <IconButton icon="sliders" label={t('search-narrow')} aria-expanded={narrowing} onclick={() => (narrowing = !narrowing)} />
  </div>
  {#if query.folder}
    <div class="folder">
      <span>{t('search-folder', { folder: query.folder })}</span>
      <IconButton icon="close" size={12} label={t('search-folder-clear')} onclick={() => search.change({ folder: '' })} />
    </div>
  {/if}
  {#if narrowing}
    <SearchField label={t('search-include')} bind:value={() => query.include, (include) => search.change({ include })} />
    <SearchField label={t('search-exclude')} bind:value={() => query.exclude, (exclude) => search.change({ exclude })} />
    <SwitchField label={t('search-ignored')} bind:checked={() => query.ignored, (ignored) => search.change({ ignored })} />
  {/if}
</form>
{#if search.error}<p role="alert">{format(search.error.key, search.error.args)}</p>{/if}
{#if search.more}<p>{t('search-more')}</p>{/if}
{#if search.rows.length}
  <VirtualRows
    bind:this={list}
    rows={search.rows}
    height={HEIGHT}
    role="tree"
    tabindex={0}
    aria-label={t('search-results')}
    aria-activedescendant={search.rows[search.current] ? `${id}-${search.current}` : undefined}
    {onkeydown}
  >
    {#snippet row(one: Row, index: number)}
      <ResultRow
        id="{id}-{index}"
        row={one}
        current={index === search.current}
        onpress={({ detail }) => {
          search.current = index;
          if (detail < 3) open(one, detail < 2);
        }}
      />
    {/snippet}
  </VirtualRows>
{/if}

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    padding: var(--space-2);
  }

  .line,
  .folder {
    display: flex;
    gap: 2px;
    align-items: center;
  }

  .count,
  .folder span {
    flex: 1;
    overflow: hidden;
    padding-inline: var(--space-1);
    color: var(--muted);
    font-size: var(--text-s);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .folder {
    border-radius: var(--radius-s);
    background: var(--raised);
  }

  p {
    margin: 0;
    padding: 0 var(--space-3) var(--space-2);
    color: var(--muted);
    font-size: var(--text-s);
    overflow-wrap: anywhere;
    user-select: text;
  }

  [role='alert'] {
    color: var(--err);
  }
</style>
