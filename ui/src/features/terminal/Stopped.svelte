<script lang="ts">
  import { getFormat, getTranslate } from '../../app/context.ts';
  import type { Message } from '../../domain/translate.ts';

  /** シェルが動いていないことを知らせる帯。 */
  let { reason, onReopen }: { reason: Message; onReopen: () => void } = $props();
  const t = getTranslate();
  const format = getFormat();
</script>

<div role="status">
  <span>{format(reason.key, reason.args)}</span>
  <button class="button primary" onclick={onReopen}>{t('terminal-reopen')}</button>
</div>

<style>
  div {
    display: flex;
    flex: none;
    gap: 8px;
    align-items: center;
    margin-block-end: 6px;
    padding: 6px 10px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--raised);
    font-size: 12px;
  }

  span {
    flex: 1;
    overflow-wrap: anywhere;
  }

  button {
    flex: none;
    padding: 2px 8px;
  }
</style>
