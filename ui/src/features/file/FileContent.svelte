<script lang="ts">
  import { onDestroy, onMount, untrack, type ComponentProps } from 'svelte';
  import { getAttach, getDocuments, getFiles, getFormat, getHost, getPlugins, getSettings, getTranslate } from '../../app/context.ts';
  import { isInside, type FileData } from '../../domain/document.ts';
  import { isWithin } from '../../domain/files.ts';
  import { rangeOf } from '../../domain/review.ts';
  import { modesOf, viewerOf, viewUrl, type Mode } from '../../domain/view.ts';
  import type { Cursor } from './editor.ts';
  import { linesIn } from './lines-in.ts';
  import FileBar from './FileBar.svelte';
  import FileNotes from './FileNotes.svelte';
  import FileNotice from './FileNotice.svelte';
  import MarkdownTools from './markdown/MarkdownTools.svelte';
  import TextEditor from './TextEditor.svelte';
  import Unshown from './view/Unshown.svelte';
  import { views } from './view/views.ts';
  import ViewSwitch from './ViewSwitch.svelte';

  /** 開いているファイル 1 つ。path が替わると、作り直す。 */
  let { task, at, focused, onData }: { task: number; at: FileData; focused: boolean; onData: (data: unknown) => Promise<void> } = $props();
  const t = getTranslate();
  const format = getFormat();
  const files = getFiles();
  const documents = getDocuments();
  const host = getHost();
  const settings = getSettings();
  const plugins = getPlugins();
  const attach = getAttach();
  const { path } = untrack(() => at);
  const file = untrack(() => documents.open(task, path));
  let cursor = $state.raw<Cursor | null>(null);
  let editor = $state<ReturnType<typeof TextEditor>>();
  let noting = $state<ReturnType<typeof FileNotes>>();
  let notes = $state.raw<ComponentProps<typeof TextEditor>['notes']>();
  let content = $state<HTMLElement>();
  let view = $state<{ find?: () => void }>();
  /** 選んだ所に、メモを付ける。見た目の側で選んでいれば、その段落に */
  function note() {
    const lines = (viewer === 'markdown' && linesIn(content, file.text)) || editor?.lines();
    if (lines) noting?.add(...lines);
  }
  /** 選んだ行を、会話に追加する */
  function quote() {
    const [from, to] = editor?.lines() ?? [];
    if (from && to) void attach(task, { source: 'file', at: `${path}:${rangeOf(from, to)}`, text: file.text.split('\n').slice(from - 1, to).join('\n') });
  }

  const viewer = $derived(viewerOf(path, file.document?.locked === 'large'));
  const modes = $derived(modesOf(viewer, file.document?.text != null));
  /** 選んでいなければ、種類ごとの初めの見せ方 */
  const mode = $derived((viewer === 'page' && !file.running ? undefined : modes.find((one) => one === at.mode)) ?? modes.find((one) => viewer === 'markdown' && one === settings.config.editor.markdown) ?? modes[0]);
  function choose(next: Mode) {
    if (next === 'view') void file.mark(false);
    file.running = true;
    void onData({ ...at, mode: next }).catch(() => {});
  }
  // 違いを見せるのは、文字を直す画面だけ
  $effect(() => {
    if ((file.against !== null || file.committed !== null) && mode === 'view' && modes.includes('source')) choose('source');
  });
  // 行を指して開いたら（検索の結果など）、その行のある、元の文字を見せる
  $effect(() => {
    if (at.line && file.turn !== at.turn && mode === 'view' && modes.includes('source')) choose(modes.includes('both') ? 'both' : 'source');
  });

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
      else if (command === 'find') (editor ?? view)?.find?.();
    }),
  );
  // ⌘P を出している間は、focused でなくなる。その間も「今のファイル」のままにする
  $effect(() => {
    if (focused) documents.front = path;
  });
  $effect(() => {
    if (documents.front === path) documents.line = (mode !== 'view' && cursor?.line) || 0;
  });
  onDestroy(() => documents.front === path && (documents.front = null));
  // 差分から開いた。開くたびに、変わった所を見せる
  $effect(() => {
    const { changes, turn } = at;
    if (!changes || !turn || turn <= file.marked) return;
    file.marked = turn;
    untrack(() => void file.mark(true));
  });
  // 直し始めたら、次に開いたファイルと入れ替えない
  $effect(() => {
    if (file.dirty && at.preview) void files.port.keep(task, path);
  });
  /** ⌘⇧V で、見た目を横に出す・しまう */
  let before: Mode = 'source';
  function onkeydowncapture(event: KeyboardEvent) {
    if (!focused || !event.metaKey || !event.shiftKey || event.altKey || document.querySelector('dialog[open]')) return;
    const noted = event.code === 'KeyA' && file.document?.text != null && isInside(path);
    if (!noted && (event.code !== 'KeyV' || !modes.includes('both'))) return;
    event.preventDefault();
    event.stopPropagation();
    if (noted) return note();
    if (mode === 'both') return choose(before);
    before = mode;
    choose('both');
  }
</script>

<!-- 作業フォルダの外のファイルは、見張っていない -->
<svelte:window onfocus={() => void file.check()} {onkeydowncapture} />

{#if file.document}
  <FileNotice {file} />
  <ViewSwitch {modes} {mode} onChange={choose}>
    {#if viewer === 'markdown' && mode !== 'view' && !file.document.locked}<MarkdownTools run={(command) => editor?.run(command)} />{/if}
  </ViewSwitch>
  {#if file.document.text !== null || viewer}
    <div bind:this={content} class="views">
      {#if mode !== 'view'}<TextEditor bind:this={editor} {file} {at} {focused} rich={mode === 'rich'} {notes} onNote={note} onQuote={plugins.agents.length ? quote : undefined} onCursor={(now) => (cursor = now)} />{/if}
      {#if viewer && (mode === 'view' || mode === 'both')}
        {#await views[viewer]() then { default: View }}
          <View bind:this={view} {task} {file} {at} url={viewUrl(task, path, file.document.version)} {focused} line={mode === 'both' ? cursor?.line : undefined} onPlace={(place) => void onData({ ...at, place }).catch(() => {})} />
        {/await}
      {/if}
    </div>
  {:else}
    <Unshown {task} {path} reason={t('file-binary')} />
  {/if}
  <FileBar {file} cursor={mode === 'view' ? null : cursor}>
    {#if isInside(path)}<FileNotes bind:this={noting} {task} {file} onNotes={(all, onEdit) => (notes = { all, onEdit })} />{/if}
  </FileBar>
{:else if file.error}
  <p role="alert">{format(file.error.key, file.error.args)}</p>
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
    user-select: text;
  }
</style>
