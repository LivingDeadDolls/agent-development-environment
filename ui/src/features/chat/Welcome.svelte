<script lang="ts">
  import { onMount } from 'svelte';
  import { getChats, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import type { Listed } from '../../domain/chat.ts';

  /** まだ何も話していない会話。このタスクで前に話した会話を、開き直せる。name は相手の表示名、current は、この会話。 */
  let { task, name, current, onOpen }: { task: number; name: string; current: number; onOpen: (chat: number) => void } = $props();
  const t = getTranslate();
  const chats = getChats();
  const workspace = getWorkspace();
  /** 並べる数。shortcut: これより古いものは CLI の chat list で開く。足りなくなったら、探す欄を付ける */
  const MOST = 8;

  let all = $state.raw<Listed[]>([]);
  onMount(async () => {
    try {
      all = await chats.list(task);
    } catch (e) {
      workspace.error = toMessage(e);
    }
  });
  /** 送っていない指示のあるものが先 */
  const past = $derived(
    all
      .filter(({ chat, tab, updated, draft }) => chat !== current && !tab && (updated > 0 || draft))
      .toSorted((a, b) => Number(b.draft) - Number(a.draft) || b.updated - a.updated)
      .slice(0, MOST),
  );
  const when = (seconds: number) => new Date(seconds * 1000).toLocaleString(document.documentElement.lang || undefined, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' });
</script>

<div class="welcome">
  <h2>{t('chat-welcome', { agent: name })}</h2>
  {#if past.length}
    <section aria-labelledby="chat-past-{current}">
      <h3 id="chat-past-{current}">{t('chat-past')}</h3>
      <ul>
        {#each past as { chat, title, updated, draft } (chat)}
          <li><button type="button" tabindex="0" onclick={() => onOpen(chat)}><span>{title}</span><time>{draft ? t('chat-draft') : when(updated)}</time></button></li>
        {/each}
      </ul>
    </section>
  {/if}
</div>

<style>
  .welcome {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-5);
    align-items: center;
    justify-content: center;
    overflow-y: auto;
    min-height: 0;
    padding: var(--space-4);
  }

  h2 {
    margin: 0;
    font-size: var(--text-xl);
    font-weight: 600;
  }

  section {
    width: min(480px, 100%);
  }

  h3 {
    margin: 0 0 var(--space-1);
    padding-inline: var(--space-3);
    color: var(--muted);
    font-size: var(--text-s);
    font-weight: 600;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  button {
    display: flex;
    gap: var(--space-3);
    justify-content: space-between;
    width: 100%;
    padding: 6px var(--space-3);
    border-radius: var(--radius-m);
    font-size: var(--text-m);
    text-align: start;
  }

  button:hover {
    background: var(--raised);
  }

  button:focus-visible {
    outline: 2px solid var(--focus);
  }

  span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  time {
    flex: none;
    color: var(--muted);
  }
</style>
