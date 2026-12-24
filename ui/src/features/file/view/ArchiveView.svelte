<script lang="ts">
  import { getAttempt, getFiles, getFormat, getTranslate, getWorkspace } from '../../../app/context.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import Dialog from '../../../components/Dialog.svelte';
  import SearchField from '../../../components/SearchField.svelte';
  import TextField from '../../../components/TextField.svelte';
  import VirtualRows from '../../../components/VirtualRows.svelte';
  import { isError } from '../../../domain/document.ts';
  import { shownName } from '../../../domain/files.ts';
  import { byteSize, inside, type ArchiveEntry } from '../../../domain/view.ts';
  import type { ViewProps } from './props.ts';
  import { takeFocus } from './take-focus.svelte.ts';
  import Unshown from './Unshown.svelte';

  /** ZIP の中のものの一覧。押すと、取り出さずに、別のタブで見る。 */
  let { task, file, url, focused }: ViewProps = $props();
  const t = getTranslate();
  const format = getFormat();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  const { port } = getFiles();
  /** 1 行の高さ（px） */
  const HEIGHT = 24;
  const id = $props.id();
  let entries = $state.raw<ArchiveEntry[] | null>(null);
  let more = $state(0);
  let error = $state<string | null>(null);
  let filter = $state('');
  let at = $state(0);
  let list = $state<ReturnType<typeof VirtualRows>>();
  /** パスワードを聞いているもの */
  let asking = $state.raw<ArchiveEntry | null>(null);
  let password = $state('');
  const rows = $derived((entries ?? []).filter(({ name }) => name.toLowerCase().includes(filter.toLowerCase())));

  $effect(() => {
    void url;
    let gone = false;
    void port
      .archive(task, file.path)
      .then((read) => gone || ([entries, more, error] = [read.entries.filter(({ folder }) => !folder), read.more, null]))
      .catch((e) => gone || (error = format(toMessage(e).key, toMessage(e).args)));
    return () => (gone = true);
  });
  let area = $state<HTMLElement>();
  takeFocus(
    () => focused,
    () => area?.querySelector<HTMLElement>('[role="listbox"]'),
  );

  async function show(entry: ArchiveEntry) {
    // 一覧が仮のタブなら、残すタブにする。しないと、中身と入れ替わる
    await port.keep(task, file.path);
    await port.show(task, inside(file.path, entry.name), { line: 0, column: 0 }, true);
  }
  async function open(entry: ArchiveEntry | undefined) {
    if (!entry) return;
    try {
      // 前に入れたパスワードで、もう読めることがある
      if (entry.locked) await port.read(task, inside(file.path, entry.name));
      await show(entry);
    } catch (e) {
      if (!isError(e, 'error-view-password')) return void (workspace.error = toMessage(e));
      [asking, password] = [entry, ''];
    }
  }
  const unlock = (entry: ArchiveEntry) => () =>
    attempt(async () => {
      await port.unlock(task, file.path, entry.name, password);
      await show(entry);
    });
  function onkeydown(event: KeyboardEvent) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const page = list?.page() ?? 1;
    const move = { ArrowDown: 1, ArrowUp: -1, PageDown: page, PageUp: -page, Home: -Infinity, End: Infinity }[event.key];
    if (move) {
      at = Math.max(0, Math.min(rows.length - 1, at + move));
      list?.reveal(at);
    } else if (event.key === 'Enter') void open(rows[at]);
    else return;
    event.preventDefault();
  }
</script>

{#if error}
  <Unshown {task} path={file.path} reason={error} />
{:else if entries}
  <div bind:this={area} class="archive">
    <div class="tools">
      <SearchField label={t('archive-filter')} bind:value={filter} />
      <span role="status">{t('archive-count', { count: rows.length })}{#if more} ・ {t('archive-more', { count: more })}{/if}</span>
    </div>
    <VirtualRows bind:this={list} {rows} height={HEIGHT} role="listbox" tabindex={0} aria-label={file.path} aria-activedescendant={rows.length ? `${id}-${at}` : undefined} {onkeydown}>
      {#snippet row(entry: ArchiveEntry, index: number)}
        <button type="button" id="{id}-{index}" class={['row', { chosen: index === at }]} role="option" aria-selected={index === at} tabindex="-1" onclick={() => ((at = index), void open(entry))}>
          <span class="name">{shownName(entry.name)}</span>
          {#if entry.locked}<span>{t('archive-locked')}</span>{/if}
          <span>{byteSize(entry.size)}</span>
        </button>
      {/snippet}
    </VirtualRows>
  </div>
{/if}
{#if asking}
  <Dialog title={t('archive-password-title')} submit={t('archive-password-submit')} cancel={t('dialog-cancel')} disabled={!password} run={unlock(asking)} onClose={() => (asking = null)}>
    <TextField label={t('archive-password')} type="password" bind:value={password} />
  </Dialog>
{/if}

<style>
  .archive {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .tools {
    display: flex;
    gap: var(--space-3);
    align-items: center;
    padding: var(--space-1) var(--space-3);
  }

  .tools > :global(input) {
    max-width: 240px;
  }

  .tools span {
    color: var(--muted);
    font-size: var(--text-s);
  }

  .row {
    display: flex;
    gap: var(--space-3);
    align-items: center;
    box-sizing: border-box;
    width: 100%;
    height: 24px;
    padding-inline: var(--space-3);
    font-size: var(--text-m);
    text-align: start;
    white-space: nowrap;
  }

  .row span {
    color: var(--muted);
    font-size: var(--text-s);
    font-variant-numeric: tabular-nums;
  }

  .row .name {
    flex: 1;
    overflow: hidden;
    color: var(--fg);
    font-size: inherit;
    text-overflow: ellipsis;
  }

  .row:hover {
    background: color-mix(in srgb, var(--raised) 50%, transparent);
  }

  :global([role='listbox']:focus) .chosen {
    background: var(--raised);
  }
</style>
