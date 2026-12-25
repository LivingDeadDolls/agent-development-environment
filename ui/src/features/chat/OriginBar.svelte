<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Icon from '../../components/Icon.svelte';

  /** 分岐した会話の上に出す、元の会話へ戻る帯。 */
  let { chat, origin }: { chat: Chat; origin: number } = $props();
  const t = getTranslate();
</script>

<div>
  <Icon name="branch" size={13} />
  <span>{t('chat-origin')}</span>
  <Button label={t('chat-origin-open')} size="small" onclick={() => chat.show(origin)} />
</div>

<style>
  div {
    display: flex;
    flex: none;
    gap: var(--space-2);
    align-items: center;
    padding: var(--space-1) var(--space-4);
    border-block-end: 1px solid var(--line);
    color: var(--muted);
    font-size: var(--text-s);
  }

  span {
    flex: 1;
  }
</style>
