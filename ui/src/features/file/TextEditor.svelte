<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { getHost, getSettings, getTranslate } from '../../app/context.ts';
  import type { OpenFile } from '../../app/documents.svelte.ts';
  import { baseName, type FileData } from '../../domain/document.ts';
  import type { Cursor, Editor } from './editor.ts';

  /** 文字のファイルを直す画面。中身（CodeMirror）は、初めて使うときに読み込む。 */
  let { file, at, focused, onCursor }: { file: OpenFile; at: FileData; focused: boolean; onCursor: (cursor: Cursor) => void } = $props();
  const t = getTranslate();
  const settings = getSettings();
  const { copy } = getHost();
  let host: HTMLDivElement;
  let editor = $state.raw<Editor>();
  export const find = () => editor?.find();

  onMount(() => {
    let gone = false;
    void import('./editor.ts').then(({ createEditor }) => {
      if (gone) return;
      const { editor: looks, terminal } = settings.config;
      const opened = createEditor(host, { file, label: baseName(file.path), editor: looks, terminal, t, onCursor, onWrap: () => void settings.set('editor', { wrap: !settings.config.editor.wrap }), copy });
      editor = opened;
      // 読み込む間に、ほかの所（ファイルの一覧や検索欄）で打ち始めていたら、奪わない
      const at = document.activeElement;
      if (focused && (at === document.body || host.closest('section')?.contains(at))) opened.focus();
    });
    return () => {
      gone = true;
      editor?.close();
    };
  });

  $effect(() => {
    // もうこの中（探す欄など）にあるなら、奪わない
    if (focused && !host.contains(document.activeElement)) untrack(() => editor)?.focus();
  });
  // 上の知らせのボタン（上書き保存など）を押すと、ボタンごと消えて、キーボードの行き先が無くなる
  $effect(() => {
    void [file.conflict, file.against, file.error];
    if (focused && document.activeElement === document.body) untrack(() => editor)?.focus();
  });
  $effect(() => editor?.configure(settings.config.editor, settings.config.terminal));
  $effect(() => {
    void [file.document?.locked, file.against, file.committed];
    editor?.update();
  });
  // 開くたびに、その行へ。取っておいた所に戻ったときは、動かない
  $effect(() => {
    const { turn = 0, line = 0, column = 0 } = at;
    if (!editor || file.turn === turn) return;
    file.turn = turn;
    if (line) untrack(() => editor!).goto(line, column);
  });
</script>

<div bind:this={host}></div>

<style>
  div {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    user-select: text;
  }
</style>
