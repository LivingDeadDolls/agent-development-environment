<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getAttempt, getPlugins, getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import MenuList, { type MenuItem } from '../../components/MenuList.svelte';
  import type { View } from '../../domain/chat.ts';

  /** 会話の全体にする、ときどき使う操作。working は、作業の途中か。 */
  let { chat, view, working }: { chat: Chat; view: View; working: boolean } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const id = $props.id();
  const plugins = getPlugins();
  let removing = $state(false);
  /** 相手にできるものの一覧。selected は、もう選んであるもの */
  const agents = (all: typeof plugins.agents, act: (agent: string) => void, selected: string | null = null): MenuItem[] =>
    all.map(({ id, name, icon }) => ({ label: name, icon: icon ? { image: icon } : 'chat', selected: id === selected, onclick: () => act(id) }));
  const others = $derived(plugins.agents.filter(({ id }) => id !== view.agent));
  const items = $derived<MenuItem[]>([
    { label: t('chat-again'), detail: t('chat-again-detail'), onclick: () => void chat.again() },
    { label: t('chat-side'), onclick: () => void chat.side() },
    ...(view.can.compact && !working && !view.queue.length ? [{ label: t('chat-compact'), onclick: () => void chat.compact() }] : []),
    ...(working
      ? []
      : [
          { label: t('chat-restart'), onclick: () => void chat.restart() },
          { label: t('chat-clear'), onclick: () => void chat.clear() },
        ]),
    ...(others.length ? [{ label: t('chat-switch'), lined: true, submenu: agents(others, (agent) => void chat.switchAgent(agent), view.next) }] : []),
    { label: t('chat-hand'), lined: !others.length, submenu: agents(plugins.agents, (agent) => void chat.hand(agent)) },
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
