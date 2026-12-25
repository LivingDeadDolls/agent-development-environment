<script lang="ts">
  /** 割合の輪。ratio は 0〜100。読み上げには出さないので、名前は、置く側のボタンに付ける。 */
  let { ratio, size = 16, tone = null }: { ratio: number; size?: number; tone?: 'warning' | 'error' | null } = $props();
</script>

<svg class={tone} width={size} height={size} viewBox="0 0 20 20" aria-hidden="true">
  <circle cx="10" cy="10" r="7.5" />
  <circle class="used" cx="10" cy="10" r="7.5" pathLength="100" stroke-dasharray="{ratio} 100" transform="rotate(-90 10 10)" />
</svg>

<style>
  circle {
    fill: none;
    stroke: var(--line);
    stroke-width: 3;
  }

  .used {
    stroke: currentcolor;
  }

  .warning .used {
    stroke: var(--warn);
  }

  .error .used {
    stroke: var(--err);
  }
</style>
