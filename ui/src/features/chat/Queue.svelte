<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import { Reorder } from '../../components/reorder.svelte.ts';
  import type { View } from '../../domain/chat.ts';
  import QueueRow from './QueueRow.svelte';

  /** 送信を待っている指示。直す・並べ替える・取り消す・今すぐ渡す。 */
  let { chat, view }: { chat: Chat; view: View } = $props();
  const t = getTranslate();
  let list = $state<HTMLUListElement>();
  /** 直しているもの */
  let editing = $state<number | null>(null);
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
    void edit(ids.at(-1) ?? null);
  }

  /** 直している間は、送らずに待ってもらう。もう送っていたら、直せない */
  async function edit(id: number | null) {
    if (await chat.hold(id)) editing = id;
  }

  async function save(id: number, text: string) {
    if (await chat.requeue(id, { text })) editing = null;
  }

  function move(id: number, by: number) {
    const place = ids.indexOf(id) + by;
    if (place >= 0 && place < ids.length) void chat.requeue(id, { place });
  }
</script>

<section aria-label={t('chat-queue')}>
  <header>
    <span>{t('chat-queue')}</span>
    {#if stopped && editing === null}<Button label={t('chat-queue-resume')} size="small" onclick={() => chat.resume()} />{/if}
  </header>
  <ul bind:this={list}>
    {#each view.queue as { id, text } (id)}
      <li class={reorder.classes(id)}>
        <QueueRow
          {text}
          editing={editing === id}
          now={view.can.steer && view.phase === 'working'}
          onGrab={(event) => reorder.press(event, id)}
          onMove={(by) => move(id, by)}
          onNow={() => chat.requeue(id, { now: true })}
          onEdit={() => edit(id)}
          onSave={(text) => save(id, text)}
          onCancel={() => edit(null)}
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
