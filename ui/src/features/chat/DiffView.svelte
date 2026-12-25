<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import { diffLines } from '../../domain/diff.ts';

  /** ファイル 1 つの変更。old が null なら、新しいファイル。 */
  let { path, old, new: after, onOpen }: { path: string; old: string | null; new: string; onOpen: () => void } = $props();
  const t = getTranslate();
  const lines = $derived(diffLines(old, after));
  const MARKS = { same: ' ', add: '+', remove: '-', gap: '⋯' };
</script>

<div class="diff">
  <button type="button" tabindex="0" data-tooltip={t('chat-open-file')} onclick={onOpen}>{path}</button>
  <div class="lines">
    {#each lines as { kind, text }, i (i)}<div class={kind}><span aria-hidden="true">{MARKS[kind]}</span>{text}</div>{/each}
  </div>
</div>

<style>
  .diff {
    overflow: hidden;
    min-width: 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
    font-family: ui-monospace, Menlo, monospace;
    font-size: var(--text-s);
    line-height: 1.6;
  }

  button {
    display: block;
    overflow: hidden;
    box-sizing: border-box;
    width: 100%;
    padding: var(--space-1) var(--space-3);
    border-block-end: 1px solid var(--line);
    color: var(--muted);
    /* 長いパスは、終わりのファイルの名前が見えるように（書き方の理由は、features/changes/ChangeRow.svelte） */
    direction: rtl;
    text-align: end;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  button::before,
  button::after {
    content: '\200e';
  }

  /* 外側に描くと、並びの端で切れる */
  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  button:hover {
    color: var(--fg);
    text-decoration: underline;
  }

  .lines {
    overflow-x: auto;
    padding-block: var(--space-1);
    user-select: text;
  }

  /* 横に長い行があっても、色が途中で切れないように */
  .lines > div {
    width: max-content;
    min-width: 100%;
    box-sizing: border-box;
    padding-inline: var(--space-3);
    white-space: pre;
  }

  span {
    display: inline-block;
    width: 2ch;
    color: var(--muted);
    user-select: none;
  }

  .add {
    background: color-mix(in srgb, var(--done) 16%, transparent);
  }

  .remove {
    background: color-mix(in srgb, var(--err) 14%, transparent);
  }

  .gap {
    color: var(--muted);
  }
</style>
