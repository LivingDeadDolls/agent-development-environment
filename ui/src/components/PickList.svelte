<script lang="ts">
  import Icon from './Icon.svelte';

  /** 説明の付いた選択肢の一覧。1 つを選ぶか、many ならいくつでも選ぶ。もう一度押すと外れる。label は読み上げの名前。 */
  interface Props {
    label: string;
    picks: { value: string; name: string; detail: string }[];
    many?: boolean;
    chosen: string[];
  }
  let { label, picks, many = false, chosen = $bindable() }: Props = $props();

  function toggle(value: string) {
    const without = chosen.filter((one) => one !== value);
    const on = without.length === chosen.length;
    chosen = [...(many ? without : []), ...(on ? [value] : [])];
  }
</script>

<div role={many ? 'group' : 'radiogroup'} aria-label={label}>
  {#each picks as { value, name, detail } (value)}
    {@const on = chosen.includes(value)}
    <!-- tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
    <button type="button" tabindex="0" role={many ? 'checkbox' : 'radio'} aria-checked={on} onclick={() => toggle(value)}>
      <span class={['mark', { many }]}>{#if on}<Icon name="check" size={10} />{/if}</span>
      <span class="text">{name}{#if detail && detail !== name}<small>{detail}</small>{/if}</span>
    </button>
  {/each}
</div>

<style>
  div {
    display: grid;
    gap: var(--space-1);
  }

  button {
    display: flex;
    gap: var(--space-2);
    align-items: flex-start;
    padding: 6px var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    font-size: var(--text-m);
    text-align: start;
  }

  button:hover,
  [aria-checked='true'] {
    background: var(--raised);
  }

  [aria-checked='true'] {
    border-color: var(--focus);
  }

  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }

  .mark {
    display: grid;
    flex: none;
    place-items: center;
    box-sizing: border-box;
    width: 14px;
    height: 14px;
    margin-block-start: 2px;
    border: 1px solid var(--muted);
    border-radius: 50%;
  }

  .many {
    border-radius: var(--radius-s);
  }

  [aria-checked='true'] .mark {
    border-color: transparent;
    background: var(--accent);
    color: var(--on-accent);
  }

  .text {
    display: grid;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  small {
    color: var(--muted);
    font-size: var(--text-s);
  }
</style>
