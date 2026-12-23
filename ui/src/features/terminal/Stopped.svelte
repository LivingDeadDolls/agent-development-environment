<script lang="ts">
  import { getFormat, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import type { MessageCall } from '../../domain/messages.gen.ts';
  import type { Message } from '../../domain/translate.ts';

  /** シェルが動いていないことを知らせる帯。 */
  let { reason, replacing, onReopen, onReplace }: { reason: Message; replacing: boolean; onReopen: () => void; onReplace: () => void } = $props();
  const t = getTranslate();
  const format = getFormat();
</script>

<div role="status">
  <span>{format(reason.key, reason.args)}</span>
  {#if reason.key === ('error-terminal-version' satisfies MessageCall[0]) && reason.args?.count}
    <Button label={t('terminal-replace')} danger size="small" disabled={replacing} onclick={onReplace} />
  {:else}
    <Button label={t('terminal-reopen')} primary size="small" onclick={onReopen} />
  {/if}
</div>

<style>
  div {
    display: flex;
    flex: none;
    /* 狭いペインでは、ボタンを文の上に回す（文が 1 文字の幅まで細くなり、ボタンがペインの外に出る） */
    flex-wrap: wrap-reverse;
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
    flex: 1 1 160px;
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
