<script lang="ts">
  import { untrack } from 'svelte';
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getFormat, getTranslate } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Dialog from '../../components/Dialog.svelte';
  import TextArea from '../../components/TextArea.svelte';
  import type { Attachment } from '../../domain/draft.ts';

  /** 抜き出した文の全部。まだ送っていなければ（editable）、コメントを書ける。 */
  let { chat, item, editable, onClose }: { chat: Chat; item: Extract<Attachment, { type: 'excerpt' }>; editable: boolean; onClose: () => void } = $props();
  const t = getTranslate();
  const format = getFormat();
  let note = $state(untrack(() => item.note));

  async function run() {
    try {
      await chat.port.annotate(chat.id, item.id, note);
      return null;
    } catch (e) {
      const { key, args } = toMessage(e);
      return format(key, args);
    }
  }
</script>

<Dialog title={item.name} submit={editable ? t('chat-excerpt-save') : undefined} cancel={t('dialog-close')} {run} {onClose}>
  {#await chat.port.text(chat.id, item.id).catch(() => null) then text}<pre>{text ?? item.brief}</pre>{/await}
  {#if editable}
    <div class="note"><TextArea label={t('chat-excerpt-note')} placeholder={t('chat-excerpt-note-example')} bind:value={note} /></div>
  {:else if item.note}
    <p>{item.note}</p>
  {/if}
</Dialog>

<style>
  pre,
  .note {
    overflow: auto;
    margin: 0;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    font-size: var(--text-m);
  }

  pre {
    max-height: 40vh;
    background: var(--bg);
    font-family: ui-monospace, Menlo, monospace;
    line-height: 1.6;
    user-select: text;
  }

  .note {
    max-height: 20vh;
    margin-block-start: var(--space-3);
  }

  .note:focus-within {
    border-color: var(--focus);
  }

  p {
    margin: var(--space-3) 0 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
