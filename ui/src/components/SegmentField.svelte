<script lang="ts" generics="T">
  import ItemIcon, { type Picture } from './ItemIcon.svelte';

  /** 見出しの付いた、並んだボタンから 1 つを選ぶ欄。2〜3 個までのときに使う（多いときは SelectField）。 */
  let { label, value = $bindable(), options }: { label: string; value: T; options: { value: T; label: string; icon?: Picture }[] } = $props();
  const id = $props.id();
</script>

<div role="radiogroup" aria-labelledby="{id}-label">
  <span id="{id}-label">{label}</span>
  <div class="box">
    {#each options as option, i (i)}
      <label>
        <!-- tabindex: 書かないと、WebKit は Tab で止まらない。隣へは、矢印のキーで移る -->
        <input type="radio" name={id} checked={option.value === value} tabindex={option.value === value ? 0 : -1} onchange={() => (value = option.value)} />
        {#if option.icon}<ItemIcon icon={option.icon} />{/if}{option.label}
      </label>
    {/each}
  </div>
</div>

<style>
  [role='radiogroup'] {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  span {
    color: var(--muted);
    font-size: var(--text-s);
    line-height: 1.5;
  }

  .box {
    display: grid;
    grid-auto-columns: minmax(0, 1fr);
    grid-auto-flow: column;
    gap: 2px;
    box-sizing: border-box;
    padding: 2px;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
  }

  /* 横に並べた欄（SelectField）と、高さをそろえる */
  label {
    position: relative;
    display: flex;
    gap: var(--space-2);
    align-items: center;
    justify-content: center;
    padding: 4px var(--space-2);
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-xl);
    line-height: 1.5;
    white-space: nowrap;
  }

  label:hover {
    color: var(--fg);
  }

  label:has(:checked) {
    background: var(--raised);
    color: var(--fg);
  }

  label:has(:focus-visible) {
    outline: 1px solid var(--focus);
  }

  /* 押す所は label の全体。読み上げと矢印のキーのために、残しておく */
  input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
  }
</style>
