<script lang="ts">
  /** 割合の円。ratio は 0〜100。label は、読み上げと、乗せたときの説明。 */
  let { ratio, tone = null, label }: { ratio: number; tone?: 'warning' | 'error' | null; label: string } = $props();
</script>

<span role="img" aria-label={label} data-tooltip={label}>
  <svg class={tone} width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
    <circle cx="7" cy="7" r="5" />
    <!-- 0 のときに、線の端の丸みだけが点で残らないように、線を描かない。上から右回り -->
    {#if ratio > 0}<circle class="used" cx="7" cy="7" r="5" pathLength="100" stroke-dasharray="{ratio} 100" transform="rotate(-90 7 7)" />{/if}
  </svg>
</span>

<style>
  span {
    display: grid;
    flex: none;
  }

  circle {
    fill: none;
    stroke: var(--line);
    stroke-width: 3;
  }

  .used {
    stroke: var(--focus);
  }

  .warning .used {
    stroke: var(--warn);
  }

  .error .used {
    stroke: var(--err);
  }
</style>
