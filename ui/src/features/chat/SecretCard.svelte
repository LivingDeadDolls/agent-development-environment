<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import TextField from '../../components/TextField.svelte';
  import type { SecretAsk } from '../../domain/chat.ts';
  import { isPlain } from '../../domain/secret.ts';

  /** エージェントに頼まれた、鍵やパスワードなどの値を渡す欄。何に使うか（detail）は、エージェントが書いたもの。 */
  let { chat, ask }: { chat: Chat; ask: SecretAsk } = $props();
  const t = getTranslate();
  let value = $state('');
  let busy = $state(false);

  async function answer(given: string | null) {
    if (busy) return;
    busy = true;
    await chat.answerSecret(ask.id, given);
    busy = false;
  }
</script>

<form
  onsubmit={(event) => {
    event.preventDefault();
    if (value.trim()) void answer(value);
  }}
>
  <b>{t('chat-secret-ask', { name: ask.name })}</b>
  {#if ask.detail}<span class="detail">{ask.detail}</span>{/if}
  <span class="note">{t('chat-secret-detail')}</span>
  <TextField label={ask.name} type="password" bind:value />
  {#if isPlain(value)}<span class="note" role="status">{t('chat-secret-plain')}</span>{/if}
  <div>
    <Button label={t('chat-secret-refuse')} size="small" disabled={busy} onclick={() => answer(null)} />
    <Button label={t('chat-secret-give')} type="submit" primary size="small" disabled={busy || !value.trim()} />
  </div>
</form>

<style>
  form {
    display: grid;
    gap: var(--space-2);
    padding: var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--raised);
    font-size: var(--text-m);
    line-height: 1.6;
  }

  .detail {
    overflow-y: auto;
    max-height: 20vh;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .note {
    color: var(--muted);
  }

  div {
    display: flex;
    gap: var(--space-2);
    justify-content: flex-end;
  }
</style>
