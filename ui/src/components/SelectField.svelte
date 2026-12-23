<script lang="ts" generics="T">
  import Icon from './Icon.svelte';

  /** 見出しの付いた、1 つを選ぶ欄。 */
  let { label, value = $bindable(), options }: { label: string; value: T; options: { value: T; label: string }[] } = $props();
  const id = $props.id();
</script>

<div>
  <label for={id}>{label}</label>
  <span>
    <select {id} bind:value>
      {#each options as option (option.value)}
        <option value={option.value}>{option.label}</option>
      {/each}
    </select>
    <Icon name="chevron-down" size={14} />
  </span>
</div>

<style>
  div {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  label {
    color: var(--muted);
    font-size: var(--text-s);
  }

  span {
    display: grid;
    align-items: center;
    color: var(--muted);
  }

  span > :global(*) {
    grid-area: 1 / 1;
  }

  span > :global(svg) {
    justify-self: end;
    margin-inline-end: var(--space-3);
    pointer-events: none;
  }

  select {
    min-width: 0;
    padding: 6px 34px 6px var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    outline: none;
    appearance: none;
    background: var(--bg);
    color: var(--fg);
    font: inherit;
    font-size: var(--text-xl);
    text-overflow: ellipsis;
  }

  select:focus {
    border-color: var(--accent);
  }
</style>
