<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';

  /** さかのぼって読んでいるときに、下の端に重ねて出す、一番下へ戻るボタン。fresh は、離れてから、新しいものが届いたか。 */
  let { fresh, onclick }: { fresh: boolean; onclick: () => void } = $props();
  const t = getTranslate();
</script>

<div>
  <button type="button" tabindex="0" class={{ fresh }} {onclick}><Icon name="arrow-down" size={13} />{fresh ? t('chat-to-end-new') : t('chat-to-end')}</button>
</div>

<style>
  /* 高さを取らずに、やり取りの上に重ねる */
  div {
    position: relative;
    z-index: 1;
    display: flex;
    flex: none;
    justify-content: center;
    height: 0;
  }

  button {
    position: absolute;
    bottom: var(--space-2);
    display: flex;
    gap: var(--space-1);
    align-items: center;
    padding: var(--space-1) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-xl);
    background: var(--panel);
    box-shadow: var(--shadow-float);
    color: var(--muted);
    font-size: var(--text-s);
  }

  button:hover {
    color: var(--fg);
  }

  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }

  .fresh {
    color: var(--done);
  }
</style>
