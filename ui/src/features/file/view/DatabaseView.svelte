<script lang="ts">
  import { getFiles, getFormat, getTranslate } from '../../../app/context.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import IconButton from '../../../components/IconButton.svelte';
  import SelectField from '../../../components/SelectField.svelte';
  import { byteSize, type DataRows, type DataTable } from '../../../domain/view.ts';
  import type { ViewProps } from './props.ts';
  import { takeFocus } from './take-focus.svelte.ts';
  import Unshown from './Unshown.svelte';

  /** SQLite のデータベースの、表の中身。見るだけ。 */
  let { task, file, url, focused }: ViewProps = $props();
  const t = getTranslate();
  const format = getFormat();
  const { port } = getFiles();
  /** 一度に見せる行の数 */
  const COUNT = 200;
  let tables = $state.raw<DataTable[] | null>(null);
  let table = $state('');
  let from = $state(0);
  let read = $state.raw<DataRows | null>(null);
  let error = $state<string | null>(null);
  /** 選んだ表を読めなかった理由 */
  let unread = $state<string | null>(null);
  let box = $state<HTMLDivElement>();
  const reason = (e: unknown) => format(toMessage(e).key, toMessage(e).args);

  $effect(() => {
    void url;
    let gone = false;
    void port
      .tables(task, file.path)
      .then((all) => {
        if (gone) return;
        [tables, error] = [all, null];
        if (!all.some(({ name }) => name === table)) table = all[0]?.name ?? '';
      })
      .catch((e) => gone || (error = reason(e)));
    return () => (gone = true);
  });
  $effect(() => {
    void url;
    if (!table) return;
    let gone = false;
    void port
      .rows(task, file.path, table, from, COUNT)
      .then((rows) => gone || ([read, unread] = [rows, null]))
      .catch((e) => gone || ([read, unread] = [null, reason(e)]));
    return () => (gone = true);
  });
  takeFocus(
    () => focused,
    () => box,
  );
  function turn(to: number) {
    from = to;
    box?.scrollTo({ top: 0 });
  }
</script>

{#if error}
  <Unshown {task} path={file.path} reason={error} />
{:else if tables?.length === 0}
  <Unshown {task} path={file.path} reason={t('database-empty')} />
{:else if tables}
  <div class="database">
    <div class="tools">
      <SelectField inline label={t('database-table')} options={tables.map(({ name, view }) => ({ value: name, label: view ? t('database-view', { name }) : name }))} bind:value={() => table, (next) => ((table = next), turn(0))} />
      {#if read}
        <IconButton icon="chevron-left" label={t('database-before')} disabled={from === 0} onclick={() => turn(Math.max(0, from - COUNT))} />
        <span role="status">{read.rows.length ? t('database-rows', { from: from + 1, to: from + read.rows.length }) : t('database-none')}</span>
        <IconButton icon="chevron-right" label={t('database-after')} disabled={read.rows.length < COUNT} onclick={() => turn(from + COUNT)} />
        {#if read.width > read.columns.length}<span>{t('table-columns', { count: read.columns.length })}</span>{/if}
      {/if}
    </div>
    {#if unread}<p role="alert">{unread}</p>{/if}
    <!-- tabindex: 矢印などで、そのまま送れるように -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div bind:this={box} class="box" tabindex="0" role="region" aria-label={table}>
      <table>
        <thead><tr>{#each read?.columns as column, i (i)}<th scope="col">{column}</th>{/each}</tr></thead>
        <tbody>
          {#each read?.rows as row, i (from + i)}
            <tr>
              {#each row as cell, j (j)}
                {#if typeof cell === 'string'}<td data-tooltip={cell.length > 60 ? cell : undefined}>{cell}</td>{:else}<td class="special">{cell ? t('database-bytes', { size: byteSize(cell.bytes) }) : t('database-null')}</td>{/if}
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
{/if}

<style>
  .database {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .tools {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    padding: var(--space-1) var(--space-3);
    color: var(--muted);
    font-size: var(--text-s);
    font-variant-numeric: tabular-nums;
  }

  .box {
    flex: 1;
    overflow: auto;
    min-height: 0;
    outline: none;
  }

  table {
    border-collapse: separate;
    border-spacing: 0;
    font-size: var(--text-m);
  }

  th {
    position: sticky;
    top: 0;
    background: var(--raised);
    text-align: start;
  }

  th,
  td {
    overflow: hidden;
    max-width: 320px;
    padding: 3px var(--space-3);
    border-block-end: 1px solid var(--line);
    border-inline-end: 1px solid var(--line);
    text-overflow: ellipsis;
    white-space: nowrap;
    user-select: text;
  }

  p {
    margin: 0;
    padding: var(--space-3);
    color: var(--err);
    font-size: var(--text-m);
    user-select: text;
  }

  .special {
    color: var(--muted);
  }
</style>
