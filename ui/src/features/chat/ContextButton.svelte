<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import MenuList, { type MenuItem } from '../../components/MenuList.svelte';
  import Meter from '../../components/Meter.svelte';
  import Ring from '../../components/Ring.svelte';
  import { costText, tokensText, type Usage } from '../../domain/chat.ts';

  /** 会話が使っている長さ（コンテキスト）の輪。押すと、数と、ここまでの費用と、圧縮するボタンが出る。 */
  let { chat, usage, compactable }: { chat: Chat; usage: Usage; compactable: boolean } = $props();
  const t = getTranslate();
  const id = $props.id();
  const ratio = $derived(Math.min(100, Math.round((usage.used / usage.size) * 100)));
  /** 上限が近づくと、エージェントが自分で要約することがある */
  const tone = $derived(ratio >= 90 ? 'error' : ratio >= 75 ? 'warning' : null);
  const items = $derived<MenuItem[]>(compactable ? [{ label: t('chat-compact'), icon: 'collapse', lined: true, onclick: () => void chat.compact() }] : []);
</script>

<button type="button" tabindex="0" popovertarget={id} aria-haspopup="menu" aria-label="{t('chat-context')} {ratio}%" data-tooltip="{t('chat-context')} {ratio}%" onpointerdowncapture={(event) => event.preventDefault()}><Ring {ratio} {tone} /></button>
<MenuList {id} label={t('chat-context')} {items}>
  {#snippet head()}
    <div class="head">
      <b>{t('chat-context')}</b>
      <span>{t('chat-context-used', { used: tokensText(usage.used), size: tokensText(usage.size), percent: ratio })}</span>
      <Meter {ratio} {tone} />
      {#if usage.cost}<span>{t('chat-context-cost', { cost: costText(usage.cost, globalThis.document?.documentElement.lang ?? '') })}</span>{/if}
    </div>
  {/snippet}
</MenuList>

<style>
  button {
    display: grid;
    flex: none;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: var(--radius-s);
    color: var(--muted);
  }

  button:hover {
    background: var(--raised);
    color: var(--fg);
  }

  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  .head {
    display: grid;
    gap: 6px;
    padding: 6px var(--space-3) var(--space-2);
    font-size: var(--text-m);
    font-variant-numeric: tabular-nums;
  }

  b {
    font-weight: 600;
  }

  span {
    color: var(--muted);
  }
</style>
