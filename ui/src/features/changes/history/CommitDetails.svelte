<script lang="ts">
  import type { TaskChanges } from '../../../app/changes.svelte.ts';
  import { getHost, getTranslate } from '../../../app/context.ts';
  import Button from '../../../components/Button.svelte';
  import IconButton from '../../../components/IconButton.svelte';
  import type { ChangedFile } from '../../../domain/changes.ts';
  import type { Logged } from '../../../domain/history.ts';
  import DiffTree from '../diff/DiffTree.svelte';

  /** 選んだコミットの、メッセージと、変わったファイル。onShow は、差分を開く（null なら、一番上から）。 */
  let { changes, commit, time, onShow, onClose }: { changes: TaskChanges; commit: Logged; time: string; onShow: (path: string | null) => void; onClose: () => void } = $props();
  const t = getTranslate();
  const host = getHost();
  /** 上下のキーで続けて送っている間は、読まない（ミリ秒） */
  const SETTLE = 120;
  /** 読んだもの。id は、どのコミットのものか */
  let read = $state.raw<{ id: string; body: string; files: ChangedFile[] } | null>(null);
  const shown = $derived(read?.id === commit.id ? read : null);

  $effect(() => {
    const { id } = commit;
    let current = true;
    const timer = setTimeout(async () => {
      const [message, listing] = await Promise.all([changes.port.message(changes.task, id).catch(() => ''), changes.port.files(changes.task, { kind: 'commit', id }).catch(() => null)]);
      if (current) read = { id, body: message.split('\n').slice(1).join('\n').trim(), files: listing?.files ?? [] };
    }, SETTLE);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });
</script>

<section aria-label={t('history-details')}>
  <div class="text">
    <div class="head">
      <button type="button" class="id" data-tooltip={t('history-copy-id')} aria-label={t('history-copy-id')} onclick={() => host.copy(commit.id)}>{commit.id.slice(0, 7)}</button>
      <span>{commit.author}</span>
      <span>{time}</span>
      <span class="space"></span>
      <Button label={t('change-open')} size="small" onclick={() => onShow(null)} />
      <IconButton icon="close" label={t('dialog-close')} onclick={onClose} />
    </div>
    <p class="subject">{commit.subject}</p>
    {#if shown?.body}<p>{shown.body}</p>{/if}
  </div>
  {#if shown?.files.length}<DiffTree files={shown.files.map((file) => ({ file, viewed: false }))} current={null} onShow={(path) => onShow(path)} />{/if}
</section>

<style>
  section {
    display: flex;
    flex: none;
    height: min(220px, 45%);
    border-block-start: 1px solid var(--line);
  }

  .text {
    overflow-y: auto;
    flex: 1;
    min-width: 0;
    padding: var(--space-1) var(--space-1) var(--space-2) var(--space-3);
    border-inline-end: 1px solid var(--line);
  }

  .head {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    color: var(--muted);
    font-size: var(--text-s);
  }

  .head span:not(.space) {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .space {
    flex: 1;
  }

  .id {
    flex: none;
    font-family: Menlo, monospace;
    font-size: var(--text-s);
  }

  .id:hover {
    color: var(--fg);
  }

  p {
    margin: var(--space-1) 0 0;
    font-size: var(--text-m);
    line-height: 1.6;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .subject {
    font-weight: 600;
  }
</style>
