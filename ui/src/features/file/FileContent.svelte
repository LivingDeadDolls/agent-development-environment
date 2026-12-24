<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import { getDocuments, getFiles, getFormat, getHost, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import type { FileData } from '../../domain/document.ts';
  import { isWithin } from '../../domain/files.ts';
  import { modesOf, viewerOf, viewUrl, type Mode } from '../../domain/view.ts';
  import type { Cursor } from './editor.ts';
  import FileBar from './FileBar.svelte';
  import FileNotice from './FileNotice.svelte';
  import MarkdownTools from './markdown/MarkdownTools.svelte';
  import TextEditor from './TextEditor.svelte';
  import { views } from './view/views.ts';
  import ViewSwitch from './ViewSwitch.svelte';

  /** 開いているファイル 1 つ。path が替わると、作り直す。 */
  let { task, at, focused, onData }: { task: number; at: FileData; focused: boolean; onData: (data: unknown) => Promise<void> } = $props();
  const t = getTranslate();
  const format = getFormat();
  const files = getFiles();
  const documents = getDocuments();
  const workspace = getWorkspace();
  const host = getHost();
  const settings = getSettings();
  const { path } = untrack(() => at);
  const file = untrack(() => documents.open(task, path));
  let cursor = $state.raw<Cursor | null>(null);
  let editor = $state<ReturnType<typeof TextEditor>>();

  const viewer = viewerOf(path);
  const modes = $derived(modesOf(viewer, file.document?.text != null));
  /** 選んでいなければ、種類ごとの初めの見せ方 */
  const mode = $derived(modes.find((one) => one === at.mode) ?? modes.find((one) => viewer === 'markdown' && one === settings.config.editor.markdown) ?? modes[0]);
  const choose = (next: Mode) => void onData({ ...at, mode: next }).catch(() => {});
  // 行を指して開いたら（検索の結果など）、その行のある、元の文字を見せる
  $effect(() => {
    if (at.line && file.turn !== at.turn && mode === 'view' && modes.includes('source')) choose(modes.includes('both') ? 'both' : 'source');
  });

  onMount(() => {
    // 別のタブにいる間に、変わったか、読めるようになっていることがある
    if (file.document || file.error) void file.check();
    return files.follow(task, (paths) => {
      if (!paths || paths.some((one) => isWithin(path, one))) void file.check();
    });
  });
  onMount(() =>
    host.onMenu((command) => {
      if (!focused || document.querySelector('dialog[open]')) return;
      if (command === 'file-save') void file.save();
      else if (command === 'find') editor?.find();
    }),
  );
  // ⌘P を出している間は、focused でなくなる。その間も「今のファイル」のままにする
  $effect(() => {
    if (focused) documents.front = path;
  });
  $effect(() => {
    if (documents.front === path && cursor) documents.line = cursor.line;
  });
  onDestroy(() => documents.front === path && (documents.front = null));
  // 直し始めたら、次に開いたファイルと入れ替えない
  $effect(() => {
    if (file.dirty && at.preview) void files.port.keep(task, path);
  });
  /** ⌘⇧V で、見た目を横に出す・しまう */
  let before: Mode = 'source';
  function onkeydowncapture(event: KeyboardEvent) {
    if (!focused || event.code !== 'KeyV' || !event.metaKey || !event.shiftKey || event.altKey || !modes.includes('both') || document.querySelector('dialog[open]')) return;
    event.preventDefault();
    event.stopPropagation();
    if (mode === 'both') return choose(before);
    before = mode;
    choose('both');
  }
  const fail = (e: unknown) => void (workspace.error = toMessage(e));
  const openOutside = () => void files.port.openOutside(task, path).catch(fail);
  const reveal = () => void files.port.reveal(task, path).catch(fail);
</script>

<!-- 作業フォルダの外のファイルは、見張っていない -->
<svelte:window onfocus={() => void file.check()} {onkeydowncapture} />

{#if file.document}
  <FileNotice {file} />
  <ViewSwitch {modes} {mode} onChange={choose}>
    {#if viewer === 'markdown' && mode !== 'view' && !file.document.locked}<MarkdownTools run={(command) => editor?.run(command)} />{/if}
  </ViewSwitch>
  {#if file.document.text !== null || viewer}
    <div class="views">
      {#if mode !== 'view'}<TextEditor bind:this={editor} {file} {at} {focused} rich={mode === 'rich'} onCursor={(now) => (cursor = now)} />{/if}
      {#if viewer && (mode === 'view' || mode === 'both')}
        {#await views[viewer]() then { default: View }}
          <View {task} {file} url={viewUrl(task, path, file.document.version || `${file.document.size}`)} {focused} line={mode === 'both' ? cursor?.line : undefined} />
        {/await}
      {/if}
    </div>
  {:else}
    <div class="none">
      <p>{file.document.locked === 'large' ? t('file-large') : t('file-binary')}</p>
      <div><Button label={t('file-open-outside')} onclick={openOutside} /><Button label={t('file-reveal')} onclick={reveal} /></div>
    </div>
  {/if}
  <FileBar {file} cursor={mode === 'view' ? null : cursor} />
{:else if file.error}
  <div class="none" role="alert"><p>{format(file.error.key, file.error.args)}</p></div>
{/if}

<style>
  .views {
    display: flex;
    flex: 1;
    min-height: 0;
  }

  .views > :global(* + *) {
    border-inline-start: 1px solid var(--line);
  }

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
