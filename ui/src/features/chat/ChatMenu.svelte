<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getAttempt, getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import MenuList, { type MenuItem } from '../../components/MenuList.svelte';
  import type { View } from '../../domain/chat.ts';

  /** 会話の全体にする、ときどき使う操作。working は、作業の途中か。 */
  let { chat, view, working }: { chat: Chat; view: View; working: boolean } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const id = $props.id();
  let removing = $state(false);
  const items = $derived<MenuItem[]>([
    ...(view.can.compact && !working && !view.queue.length ? [{ label: t('chat-compact'), onclick: () => void chat.compact() }] : []),
    ...(working
      ? []
      : [
          { label: t('chat-restart'), onclick: () => void chat.restart() },
          { label: t('chat-clear'), onclick: () => void chat.clear() },
        ]),
    { label: t('chat-remove'), lined: true, onclick: () => (removing = true) },
  ]);
</script>

<IconButton icon="more" size={16} label={t('chat-more')} popovertarget={id} aria-haspopup="menu" />
<MenuList {id} label={t('chat-more')} {items} />
{#if removing}
  <Dialog title={t('chat-remove-title', { title: view.title })} submit={t('chat-remove-submit')} cancel={t('dialog-cancel')} danger run={() => attempt(() => chat.port.remove(chat.id))} onClose={() => (removing = false)}>
    <p>{t('chat-remove-detail')}</p>
  </Dialog>
{/if}

<style>
  p {
    margin: 0;
  }
</style>
