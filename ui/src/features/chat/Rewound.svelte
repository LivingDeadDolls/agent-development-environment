<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Icon from '../../components/Icon.svelte';

  /** 会話を戻した所。turns は、戻した往復の数。onUndo があれば、元に戻せる。 */
  let { turns, onUndo }: { turns: number; onUndo: (() => void) | null } = $props();
  const t = getTranslate();
</script>

<div>
  <Icon name="rotate-left" size={13} />
  <span>{t('chat-rewound', { count: turns })}</span>
  {#if onUndo}<Button label={t('chat-undo')} size="small" onclick={onUndo} />{/if}
</div>

<style>
  div {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    color: var(--muted);
    font-size: var(--text-s);
  }
</style>
