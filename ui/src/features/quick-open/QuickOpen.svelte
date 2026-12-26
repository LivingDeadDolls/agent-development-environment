<script lang="ts">
  import { onDestroy, tick, untrack } from 'svelte';
  import { getDocuments, getFiles, getFormat, getSearches, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import FileIcon from '../../components/FileIcon.svelte';
  import Marked from '../../components/Marked.svelte';
  import PickDialog, { type PickRow } from '../../components/PickDialog.svelte';
  import { baseName, folderOf } from '../../domain/document.ts';
  import { shownName } from '../../domain/files.ts';
  import { splitPlace, type FoundSymbol, type Mark } from '../../domain/find.ts';

  /** ファイルを名前で開く。「#」で始めると関数などの名前、「:12」なら今のファイルの行。置くと開き、閉じると onClose が呼ばれる。 */
  let { task, onClose }: { task: number; onClose: () => void } = $props();
  const t = getTranslate();
  const format = getFormat();
  const { port: finder } = getSearches();
  const { port: files } = getFiles();
  const documents = getDocuments();
  const workspace = getWorkspace();
  /** 名前を集めている間、聞き直すまで（ミリ秒） */
  const AGAIN = 300;

  /** 1 行。marks は path の中か、関数などなら name の中 */
  interface Found {
    path: string;
    marks: Mark[];
    line: number;
    column: number;
    ignored?: boolean;
    name?: string;
    kind?: FoundSymbol['kind'];
  }
  type Row = PickRow & Found;
  let query = $state('');
  let rows = $state.raw<Row[]>([]);
  let note = $state<string | null>(null);
  /** rows は、どの文字の答えか */
  let answered = $state<string | null>(null);
  let fresh = true;
  let turn = 0;
  const letters = $derived({ function: t('symbol-letter-function'), type: t('symbol-letter-type'), value: t('symbol-letter-value') });

  async function find(asked: string): Promise<{ found: Found[]; more: boolean }> {
    const first = fresh;
    fresh = false;
    if (asked.startsWith('#')) return { found: await finder.symbols(task, asked.slice(1), first), more: false };
    const { name, line, column } = splitPlace(asked);
    // 行だけなら、今のファイル
    if (!name && line && documents.front !== null) return { found: [{ path: documents.front, marks: [], line, column }], more: false };
    const { found, more } = await finder.names(task, name, first);
    return { found: found.map(({ text, marks, ignored }) => ({ path: text, marks, ignored, line, column })), more };
  }
  /** まだ探していて、1 つも見つかっていない */
  let waiting = $state(false);
  async function ask(asked: string) {
    const mine = ++turn;
    try {
      const { found, more } = await find(asked);
      // 待つ間に、続きを打った
      if (mine !== turn) return;
      [rows, answered] = [found.map((one, i) => ({ ...one, id: `${asked}:${i}`, label: one.name ?? one.path, icon: { file: one.path } })), asked];
      waiting = more && !found.length;
      note = found.length ? null : more ? t('quick-open-wait') : t('find-none');
      if (more) setTimeout(() => mine === turn && void ask(asked), AGAIN);
    } catch (e) {
      if (mine !== turn) return;
      const { key, args } = toMessage(e);
      [rows, note, answered, waiting] = [[], format(key, args), asked, false];
    }
  }
  $effect(() => {
    const asked = query;
    untrack(() => void ask(asked));
  });
  onDestroy(() => {
    turn++;
    finder.closeNames();
  });

  function open({ path, line, column }: Row) {
    // PickDialog は、選んだときには、閉じたことを知らせない
    onClose();
    void files.show(task, path, { line, column }, false).then(
      // 閉じると、キーボードは開く前の所に戻る。その後で、開いたファイルに向ける
      () => tick().then(() => workspace.toTerminal()),
      (e) => (workspace.error = toMessage(e)),
    );
  }
</script>

<PickDialog label={t('quick-open')} hint={t('quick-open-hint')} bind:value={query} groups={[{ title: '', rows }]} stale={answered !== query} loading={waiting} none={note ?? ''} onPick={open} {onClose}>
  {#snippet content({ path, marks, ignored, name, kind }: Row)}
    {#if name !== undefined && kind}
      <span class="letter">{letters[kind]}</span>
      <span class="name"><Marked text={name} {marks} /></span>
      <span class="folder">{shownName(path)}</span>
    {:else}
      <span class="letter"><FileIcon name={path} /></span>
      <span class={['name', { ignored }]}><Marked text={shownName(baseName(path))} {marks} shift={path.length - baseName(path).length} /></span>
      <span class={['folder', { ignored }]}><Marked text={shownName(folderOf(path))} {marks} /></span>
    {/if}
  {/snippet}
</PickDialog>

<style>
  .letter {
    display: grid;
    flex: none;
    place-items: center;
    width: 14px;
    color: var(--muted);
    font-size: var(--text-s);
  }

  .name,
  .folder {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: pre;
  }

  .name {
    flex: none;
    max-width: 70%;
  }

  .folder {
    color: var(--muted);
    font-size: var(--text-s);
  }

  .ignored {
    opacity: 0.7;
  }
</style>
