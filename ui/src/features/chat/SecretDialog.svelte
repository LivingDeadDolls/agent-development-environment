<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getFormat, getTranslate } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Dialog from '../../components/Dialog.svelte';
  import TextField from '../../components/TextField.svelte';
  import { isPlain } from '../../domain/secret.ts';

  /** 鍵やパスワードなどの値を、会話に残さずに渡す。 */
  let { chat, onClose }: { chat: Chat; onClose: () => void } = $props();
  const t = getTranslate();
  const format = getFormat();
  let name = $state('API_KEY');
  let value = $state('');

  async function run() {
    try {
      await chat.port.attachSecret(chat.id, name, value);
      return null;
    } catch (e) {
      const { key, args } = toMessage(e);
      return format(key, args);
    }
  }
</script>

<Dialog title={t('chat-secret-title')} submit={t('chat-secret-submit')} cancel={t('dialog-cancel')} disabled={!name.trim() || !value.trim()} {run} {onClose}>
  <p>{t('chat-secret-detail')}</p>
  <TextField label={t('chat-secret-name')} bind:value={name} />
  <TextField label={t('chat-secret-value')} type="password" bind:value />
  {#if isPlain(value)}<p role="status">{t('chat-secret-plain')}</p>{/if}
</Dialog>

<style>
  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
