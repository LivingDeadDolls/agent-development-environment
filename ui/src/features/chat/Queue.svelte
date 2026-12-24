<script lang="ts">
  import { tick } from 'svelte';
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import { Reorder } from '../../components/reorder.svelte.ts';
  import type { View } from '../../domain/chat.ts';
  import QueueRow from './QueueRow.svelte';

  /** 送信を待っている指示。直す・並べ替える・取り消す・今すぐ渡す。onLeave は、直し終えて、キーボードの行き先が無くなったとき。 */
  let { chat, view, onLeave }: { chat: Chat; view: View; onLeave: () => void } = $props();
  const t = getTranslate();
  let list = $state<HTMLUListElement>();
  const ids = $derived(view.queue.map(({ id }) => id));
  const reorder = new Reorder(
    'y',
    () => ids,
    () => list?.children ?? [],
    (id, place) => void chat.requeue(id, { place }),
  );
  /** 失敗した・止めた・開き直した後は、押すまで送らない */
  const stopped = $derived(view.phase === 'idle' || view.phase === 'ready');

  /** 最後のものを直す。 */
  export function editLast() {
    void chat.edit(ids.at(-1) ?? null);
  }

  /** 直し終えると、打っていた欄が消える */
  async function leave(done: Promise<unknown>) {
    await done;
    await tick();
    onLeave();
  }

  /** 並びの中で動かす。動かした行のつまみは、差し込み直されて、キーボードを失う */
  async function move(id: number, by: number, grip: HTMLElement) {
    const place = ids.indexOf(id) + by;
    if (place < 0 || place >= ids.length) return;
    await chat.requeue(id, { place });
    await tick();
    grip.focus();
  }
</script>

<section aria-label={t('chat-queue')}>
  <header>
    <span>{t('chat-queue')}</span>
    <div>
      {#if view.queue.length > 1 && view.held === null}<Button label={t('chat-queue-merge')} size="small" onclick={() => chat.merge()} />{/if}
      {#if stopped && view.held === null}<Button label={t('chat-queue-resume')} size="small" onclick={() => chat.resume()} />{/if}
    </div>
  </header>
  <ul bind:this={list}>
    {#each view.queue as { id, text, attachments } (id)}
      <li class={reorder.classes(id)}>
        <QueueRow
          text={view.held === id ? chat.edited(id, text) : text}
          attached={attachments.map(({ name }) => name).join(', ')}
          editing={view.held === id}
          now={view.can.steer && view.phase === 'working'}
          onGrab={(event) => reorder.press(event, id)}
          onMove={(by, grip) => move(id, by, grip)}
          onNow={() => chat.requeue(id, { now: true })}
          onEdit={() => chat.edit(id)}
          onType={(text) => chat.keepEdit(id, text)}
          onSave={(text) => leave(chat.saveEdit(id, text))}
          onCancel={() => leave(chat.edit(null))}
          onRemove={() => chat.unqueue(id)}
        />
      </li>
    {/each}
  </ul>
</section>

<style>
  section {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: 2px;
    max-height: 30vh;
    padding: var(--space-1) var(--space-2) var(--space-2) var(--space-3);
    border: 1px dashed var(--line);
    border-radius: var(--radius-l);
    font-size: var(--text-m);
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 24px;
    color: var(--muted);
    font-size: var(--text-s);
  }

  header div {
    display: flex;
    gap: var(--space-1);
  }

  ul {
    overflow-y: auto;
    min-height: 0;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li.dragged {
    opacity: 0.4;
  }

  li.before {
    box-shadow: inset 0 2px var(--focus);
  }

  li.after {
    box-shadow: inset 0 -2px var(--focus);
  }
</style>
