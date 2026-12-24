<script lang="ts">
  /** 押すとオンとオフが替わる、文字の小さなボタン。text は記号（Aa など）、label は読み上げの名前で、乗せたときの説明にもなる。 */
  let { text, label, on = $bindable() }: { text: string; label: string; on: boolean } = $props();
</script>

<!-- 押しても、使っていた欄からキーボードを奪わない -->
<button type="button" aria-label={label} aria-pressed={on} data-tooltip={label} onpointerdowncapture={(event) => event.preventDefault()} onclick={() => (on = !on)}><kbd>{text}</kbd></button>

<style>
  button {
    display: grid;
    flex: none;
    place-items: center;
    min-width: 24px;
    height: 24px;
    border: 1px solid transparent;
    border-radius: var(--radius-s);
    color: var(--muted);
  }

  button:hover {
    background: var(--raised);
    color: var(--fg);
  }

  [aria-pressed='true'],
  [aria-pressed='true']:hover {
    border-color: var(--focus);
    background: var(--raised);
    color: var(--fg);
  }

  kbd {
    font: inherit;
    font-size: var(--text-s);
  }
</style>
