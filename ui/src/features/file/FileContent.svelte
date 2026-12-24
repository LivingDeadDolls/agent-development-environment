<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import { getDocuments, getFiles, getFormat, getHost, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import type { FileData } from '../../domain/document.ts';
  import { isWithin } from '../../domain/files.ts';
  import type { Cursor } from './editor.ts';
  import FileBar from './FileBar.svelte';
  import FileNotice from './FileNotice.svelte';
  import TextEditor from './TextEditor.svelte';

  /** 開いているファイル 1 つ。path が替わると、作り直す。 */
  let { task, at, focused }: { task: number; at: FileData; focused: boolean } = $props();
  const t = getTranslate();
  const format = getFormat();
  const files = getFiles();
  const documents = getDocuments();
  const workspace = getWorkspace();
  const host = getHost();
  const { path } = untrack(() => at);
  const file = untrack(() => documents.open(task, path));
  let cursor = $state.raw<Cursor | null>(null);
  let editor = $state<ReturnType<typeof TextEditor>>();

  onMount(() => {
    // 別のタブにいる間に、変わったか、読めるようになっていることがある
    if (file.document || file.error) void file.check();
    return files.follow(task, (paths) => {
      if (!paths || paths.some((one) => isWithin(path, one))) void file.check();
      // コミットか、ブランチの切り替え
      if (file.committed !== null && (!paths || paths.includes('.git'))) void file.mark(true);
    });
  });
  onMount(() =>
    host.onMenu((command) => {
      if (!focused || document.querySelector('dialog[open]')) return;
      if (command === 'file-save') void file.save();
      else if (command === 'file-changes') void file.mark(file.committed === null);
      else if (command === 'find') editor?.find();
    }),
  );
  // ⌘P を出している間は、focused でなくなる。その間も「今のファイル」のままにする
  $effect(() => {
    if (focused) documents.front = path;
  });
  onDestroy(() => documents.front === path && (documents.front = null));
  // 差分から開いた。開くたびに、変わった所を見せる
  $effect(() => {
    const { changes, turn } = at;
    if (changes && turn !== undefined) untrack(() => void file.mark(true));
  });
  // 直し始めたら、次に開いたファイルと入れ替えない
  $effect(() => {
    if (file.dirty && at.preview) void files.port.keep(task, path);
  });
  const fail = (e: unknown) => void (workspace.error = toMessage(e));
  const openOutside = () => void files.port.openOutside(task, path).catch(fail);
  const reveal = () => void files.port.reveal(task, path).catch(fail);
</script>

<!-- 作業フォルダの外のファイルは、見張っていない -->
<svelte:window onfocus={() => void file.check()} />

{#if file.document}
  <FileNotice {file} />
  {#if file.document.text !== null}
    <TextEditor bind:this={editor} {file} {at} {focused} onCursor={(now) => (cursor = now)} />
  {:else}
    <div class="none">
      <p>{file.document.locked === 'large' ? t('file-large') : t('file-binary')}</p>
      <div><Button label={t('file-open-outside')} onclick={openOutside} /><Button label={t('file-reveal')} onclick={reveal} /></div>
    </div>
  {/if}
  <FileBar {file} {cursor} />
{:else if file.error}
  <div class="none" role="alert"><p>{format(file.error.key, file.error.args)}</p></div>
{/if}

<style>
  .none {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-3);
    align-items: center;
    justify-content: center;
    min-height: 0;
    padding: var(--space-4);
    color: var(--muted);
    font-size: var(--text-m);
    text-align: center;
  }

  .none div {
    display: flex;
    gap: var(--space-2);
    color: var(--fg);
  }

  p {
    margin: 0;
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
