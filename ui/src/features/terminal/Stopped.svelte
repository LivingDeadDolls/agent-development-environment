<script lang="ts">
  import { getFormat, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import type { Message } from '../../domain/translate.ts';

  /** シェルが動いていないことを知らせる帯。 */
  let { reason, onReopen }: { reason: Message; onReopen: () => void } = $props();
  const t = getTranslate();
  const format = getFormat();
</script>

<div role="status">
  <span>{format(reason.key, reason.args)}</span>
  <Button label={t('terminal-reopen')} primary size="small" onclick={onReopen} />
</div>

<style>
  div {
    display: flex;
    flex: none;
    gap: var(--space-2);
    align-items: center;
    margin-block-end: 6px;
    padding: 6px 10px;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--raised);
    font-size: var(--text-m);
  }

  span {
    flex: 1;
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
