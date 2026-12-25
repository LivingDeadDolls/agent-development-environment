<script lang="ts">
  import { untrack } from 'svelte';
  import type { Chat, Entry } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import type { IconName } from '../../components/icons.ts';
  import { isOver, titleOf, workOf, type Item, type Numbered, type Progress, type Work } from '../../domain/chat.ts';
  import Reply from './Reply.svelte';
  import Spinner from './Spinner.svelte';
  import Steps from './Steps.svelte';
  import ToolDetail from './ToolDetail.svelte';

  /** 作業の 1 行。押すと、中身が開く。サブエージェントなら、その中を見る。 */
  let { chat, entry, openLink, onOpen }: { chat: Chat; entry: Entry; openLink: (href: string) => void; onOpen: (one: Numbered) => void } = $props();
  const t = getTranslate();
  let open = $state(false);
  const item = $derived(entry.item);

  const WORKS: Record<Work, IconName> = { execute: 'terminal', edit: 'compose', read: 'eye', search: 'search', agent: 'agents', other: 'more' };
  const lineOf = (text: string) => text.trim().split('\n')[0]!.replace(/[*`#]/g, '');
  const alive = $derived(item.type === 'subagent' ? chat.isRunning(entry.number) : chat.alive);

  /** 確認の答え。待っている間は、入力欄の上に出ている */
  function answered({ options, answer }: Extract<Item, { type: 'permission' }>): string {
    const chosen = options.find(({ id }) => id === answer);
    if (!chosen) return chat.view?.asks.includes(entry.number) ? t('chat-permission-waiting') : t('chat-permission-none');
    return chosen.kind.startsWith('allow') ? t('chat-permission-allowed', { choice: chosen.name }) : t('chat-permission-rejected', { choice: chosen.name });
  }

  const row = $derived.by((): { icon: IconName; text: string; mono?: boolean; progress?: Progress; more: boolean } => {
    if (item.type === 'subagent') return { icon: 'agents', text: [item.title || t('chat-subagent'), item.detail].filter(Boolean).join(' — '), progress: item.progress, more: true };
    if (item.type === 'tool') return { icon: WORKS[workOf(item.kind)], text: titleOf(item.title) || item.kind, mono: item.kind === 'execute', progress: item.progress, more: true };
    if (item.type === 'plan') return { icon: 'list', text: t('chat-plan', { done: item.steps.filter(({ progress }) => progress === 'completed').length, count: item.steps.length }), more: true };
    if (item.type === 'permission') return { icon: 'circle-check', text: answered(item), more: false };
    if (item.type === 'question') return { icon: 'chat', text: item.message, more: !!item.answer };
    return { icon: 'bulb', text: lineOf(entry.text) || t('chat-thought'), more: true };
  });
  /** 行に、中身の文字がそのまま出ている（探した文字に印を付ける所） */
  const whole = $derived(item.type === 'tool' || item.type === 'question' || item.type === 'subagent');
  $effect(() => {
    if (chat.shown?.number === entry.number && untrack(() => row.more && !whole)) open = true;
  });
  const answers = $derived(item.type === 'question' && item.answer ? Object.values(item.answer).flat().map(String).filter(Boolean) : []);
</script>

<li data-number={entry.number}>
  <button type="button" tabindex="0" aria-expanded={row.more && item.type !== 'subagent' ? open : undefined} disabled={!row.more} onclick={() => (item.type === 'subagent' ? onOpen({ number: entry.number, item }) : (open = !open))}>
    <Icon name={row.icon} size={13} />
    <span class={['text', { mono: row.mono }]} data-words={whole ? '' : undefined}>{row.text}</span>
    {#if row.progress === 'failed'}<span class="failed">{t('chat-tool-failed')}</span>
    {:else if row.progress === 'cancelled'}<span>{t('chat-tool-cancelled')}</span>
    {:else if row.progress && !isOver(row.progress) && alive}<Spinner />{/if}
  </button>
  {#if open}
    <div class="detail">
      {#if item.type === 'tool'}
        <ToolDetail {chat} number={entry.number} changes={entry.changes} title={item.title} {openLink} />
      {:else if item.type === 'plan'}
        <Steps steps={item.steps} />
      {:else if item.type === 'thought'}
        <Reply text={entry.text} {openLink} />
      {:else if item.type === 'question'}
        <p>{answers.length ? answers.join('\n') : t('chat-question-skipped')}</p>
      {/if}
    </div>
  {/if}
</li>

<style>
  button {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    width: 100%;
    padding: 3px var(--space-1);
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-m);
    text-align: start;
  }

  button:disabled {
    opacity: 1;
  }

  /* 外側に描くと、並びの端で切れる */
  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  button:hover:enabled {
    background: color-mix(in srgb, var(--raised) 60%, transparent);
    color: var(--fg);
  }

  .text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .mono {
    font-family: ui-monospace, Menlo, monospace;
    font-size: var(--text-s);
  }

  .failed {
    flex: none;
    color: var(--err);
  }

  .detail {
    margin: 2px 0 var(--space-2) 21px;
    color: color-mix(in srgb, var(--fg) 85%, transparent);
    font-size: var(--text-m);
  }

  p {
    margin: 0;
    white-space: pre-wrap;
    user-select: text;
  }
</style>
