<script lang="ts">
  import ValueField from './ValueField.svelte';

  /** 色を選ぶ欄。見本を押すと macOS の色の画面が開き、色の値（#rrggbb）を打ち込んでもよい。引きずって選ぶ間は、onchange が続けて呼ばれる。 */
  let { label, value, onchange }: { label: string; value: string; onchange: (value: string) => Promise<void> } = $props();
  const hex = /^#?([\da-f]{6})$/i;

  // 色として読めないものは、元の値に戻る
  async function commit(text: string) {
    const typed = hex.exec(text.trim());
    if (typed) await onchange(`#${typed[1].toLowerCase()}`);
  }
</script>

<div>
  <!-- tabindex: 書かないと、WebKit は Tab で止まらない -->
  <input type="color" tabindex="0" aria-label={label} {value} oninput={({ currentTarget }) => void onchange(currentTarget.value)} />
  <ValueField {label} {value} {commit} />
</div>

<style>
  div {
    display: flex;
    gap: var(--space-2);
    align-items: center;
  }

  [type='color'] {
    box-sizing: border-box;
    width: 36px;
    height: 24px;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: none;
    appearance: none;
  }

  [type='color']::-webkit-color-swatch-wrapper {
    padding: 0;
  }

  [type='color']::-webkit-color-swatch {
    border: 0;
    border-radius: var(--radius-s);
  }

  [type='color']:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }

  div > :global([type='text']) {
    width: 84px;
  }
</style>
