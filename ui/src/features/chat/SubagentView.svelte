<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import type { Numbered } from '../../domain/chat.ts';
  import Elapsed from './Elapsed.svelte';
  import Spinner from './Spinner.svelte';
  import Timeline from './Timeline.svelte';
  import TimelineMenu from './TimelineMenu.svelte';

  /** サブエージェントの中のやり取り。見るだけで、上の帯から戻る。chat は、元の会話。 */
  interface Props {
    chat: Chat;
    one: Numbered;
    /** キーボードの相手か */
    focused: boolean;
    openLink: (href: string) => void;
    onOpen: (one: Numbered) => void;
    onBack: () => void;
  }
  let { chat, one, focused, openLink, onOpen, onBack }: Props = $props();
  const t = getTranslate();
  const inside = untrack(() => new Chat(chat.id, chat.port, one.number));
  onMount(() => inside.open());
  let root: HTMLDivElement;
  // 押した行は消えるので、キーボードの行き先を作る。Escape で戻れるように
  $effect(() => {
    if (focused && !root.contains(document.activeElement)) root.querySelector('button')?.focus();
  });

  const running = $derived(chat.view?.subagents.find(({ number }) => number === one.number)?.item);
  /** 終わると、動いているものの一覧から消える。その中のサブエージェントなら、終わり方は分からない */
  const item = $derived(running ?? chat.item(one.number) ?? one.item);
  const result = $derived(item.type !== 'subagent' ? '' : item.progress === 'failed' ? t('chat-tool-failed') : item.progress === 'cancelled' ? t('chat-tool-cancelled') : t('chat-subagent-done'));

  function onkeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    onBack();
  }
</script>

<div class="view" bind:this={root} role="presentation" {onkeydown}>
  {#if item.type === 'subagent'}
    <header>
      <Button label={t('chat-subagent-back')} icon="arrow-left" size="small" onclick={onBack} />
      <strong>{item.title || t('chat-subagent')}</strong>
      <span class="detail">{[item.detail, item.model].filter(Boolean).join(' · ')}</span>
      {#if running}<Spinner /><Elapsed since={item.since} />{:else}{result}{/if}
      {#if running && item.stoppable}<Button label={t('chat-stop')} size="small" onclick={() => chat.stopSubagent(one.number)} />{/if}
    </header>
  {/if}
  <TimelineMenu chat={inside} {openLink}><Timeline chat={inside} {openLink} {onOpen} /></TimelineMenu>
  {#if inside.error}<p role="alert">{t('chat-missing')}</p>{/if}
</div>

<style>
  .view {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  header {
    display: flex;
    flex: none;
    gap: var(--space-2);
    align-items: center;
    padding: var(--space-1) var(--space-3);
    border-block-end: 1px solid var(--line);
    color: var(--muted);
    font-size: var(--text-s);
  }

  strong {
    flex: none;
    overflow: hidden;
    max-width: 50%;
    color: var(--fg);
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .detail {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  p {
    margin: 0;
    padding: var(--space-3);
    color: var(--err);
  }
</style>
