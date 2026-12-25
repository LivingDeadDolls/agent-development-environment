<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getPlugins, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Icon from '../../components/Icon.svelte';
  import type { View } from '../../domain/chat.ts';

  /** 今の作業が終わったら、相手が替わることの知らせ。agent は、替わる相手（プラグイン）。 */
  let { chat, view, agent }: { chat: Chat; view: View; agent: string } = $props();
  const t = getTranslate();
  const name = $derived(getPlugins().all.find(({ id }) => id === agent)?.name ?? agent);
</script>

<div role="status">
  <Icon name="corner-up-right" size={13} />
  <span>{t('chat-next', { agent: name })}</span>
  <Button label={t('chat-next-cancel')} size="small" onclick={() => chat.switchAgent(view.agent)} />
</div>

<style>
  div {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    padding-inline: var(--space-1);
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
