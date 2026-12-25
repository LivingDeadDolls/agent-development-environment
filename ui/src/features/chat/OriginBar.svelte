<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Icon from '../../components/Icon.svelte';
  import type { IconName } from '../../components/icons.ts';
  import type { View } from '../../domain/chat.ts';

  /** 分岐したか、引き継いだ会話の上に出す、元の会話へ戻る帯。 */
  let { chat, view, origin }: { chat: Chat; view: View; origin: number } = $props();
  const t = getTranslate();
</script>

<div>
  <Icon name={{ fork: 'branch', handed: 'corner-up-right', side: 'chat' }[view.born] as IconName} size={13} />
  <span>{view.born === 'fork' ? t('chat-origin') : view.born === 'side' ? t('chat-origin-side') : view.briefing ? t('chat-origin-briefing') : t('chat-origin-handed')}</span>
  {#if chat.entries.some(({ item }) => item.type === 'agent')}<Button label={t('chat-origin-bring')} size="small" onclick={() => chat.bring(origin)} />{/if}
  <Button label={t('chat-origin-open')} size="small" onclick={() => chat.show(origin)} />
</div>

<style>
  div {
    display: flex;
    flex: none;
    /* 狭いペインでは、ボタンを文の下に回す */
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-2);
    align-items: center;
    padding: var(--space-1) var(--space-4);
    border-block-end: 1px solid var(--line);
    color: var(--muted);
    font-size: var(--text-s);
  }

  span {
    flex: 1 1 200px;
  }
</style>
