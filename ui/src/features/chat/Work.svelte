<script lang="ts">
  import { untrack } from 'svelte';
  import type { Chat, Entry } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import type { IconName } from '../../components/icons.ts';
  import { countWorks, type Numbered, type Work } from '../../domain/chat.ts';
  import WorkRow from './WorkRow.svelte';

  /** 続けて行った作業のまとまり。閉じている間は、種類ごとの数だけを見せる。live は、今進んでいるもので、最後のほうを見せる。考えた内容だけなら、まとめない。 */
  let { chat, entries, live, openLink, onOpen }: { chat: Chat; entries: Entry[]; live: boolean; openLink: (href: string) => void; onOpen: (one: Numbered) => void } = $props();
  const t = getTranslate();

  /** 進んでいる間、閉じていても見せる数 */
  const RECENT = 4;
  const ICONS: Record<Work, IconName> = { execute: 'terminal', edit: 'compose', read: 'eye', search: 'search', agent: 'agents', other: 'more' };
  const label = (work: Work): string => ({ execute: t('chat-work-execute'), edit: t('chat-work-edit'), read: t('chat-work-read'), search: t('chat-work-search'), agent: t('chat-work-agent'), other: t('chat-work-other') })[work];

  let open = $state(false);
  // 探して見つけたものが中にあれば、開いて見せる
  $effect(() => {
    const { shown } = chat;
    if (shown && untrack(() => entries).some(({ number }) => number === shown.number)) open = true;
  });
  const counts = $derived(countWorks(entries.map(({ item }) => item)));
  const count = $derived(counts.reduce((sum, [, count]) => sum + count, 0));
  /** 会話そのものでは、動いているサブエージェントは、入力欄の上に並んでいる */
  const listed = ({ item, number }: Entry) => chat.within === null && item.type === 'subagent' && chat.isRunning(number);
  const shown = $derived(open || !count ? entries : live ? entries.filter((entry) => !listed(entry)).slice(-RECENT) : []);
</script>

{#if count}
  <button type="button" tabindex="0" aria-expanded={open} onclick={() => (open = !open)}>
    <span class={['fold', { open }]}><Icon name="chevron-right" size={12} /></span>
    <span>{t('chat-work', { count })}</span>
    {#each counts as [work, count] (work)}
      <span class="count" role="img" aria-label="{label(work)} {count}" data-tooltip={label(work)}><Icon name={ICONS[work]} size={12} />{count}</span>
    {/each}
  </button>
{/if}
{#if shown.length}
  <ul class={{ inside: count }}>
    {#each shown as entry (entry.number)}<WorkRow {chat} {entry} {openLink} {onOpen} />{/each}
  </ul>
{/if}

<style>
  button {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    padding: 2px var(--space-1);
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-m);
  }

  /* 外側に描くと、並びの端で切れる */
  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  button:hover {
    color: var(--fg);
  }

  .fold {
    display: grid;
    transition: rotate 150ms;
  }

  .fold.open {
    rotate: 90deg;
  }

  .count {
    display: flex;
    gap: 3px;
    align-items: center;
    font-variant-numeric: tabular-nums;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .inside {
    margin: var(--space-1) 0 0 9px;
    padding-inline-start: var(--space-2);
    border-inline-start: 1px solid var(--line);
  }
</style>
