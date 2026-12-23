<script lang="ts">
  /** オンとオフを切り替えるスイッチ。label は読み上げの名前。 */
  let { label, checked, disabled = false, onchange }: { label: string; checked: boolean; disabled?: boolean; onchange?: (checked: boolean) => void } = $props();
</script>

<!-- tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
<button type="button" role="switch" tabindex="0" aria-checked={checked} aria-label={label} {disabled} onclick={() => onchange?.(!checked)}><span></span></button>

<style>
  button {
    flex: none;
    box-sizing: border-box;
    width: 36px;
    height: 20px;
    padding: 2px;
    border-radius: var(--radius-xl);
    background: var(--line);
    transition: background-color 150ms;
  }

  span {
    display: block;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--knob);
    transition: translate 150ms;
  }

  [aria-checked='true'] {
    background: var(--accent);
  }

  [aria-checked='true'] span {
    translate: 16px;
  }

  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
