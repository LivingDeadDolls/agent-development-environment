<script lang="ts">
  /** 割合の棒。ratio は 0〜100。読み上げには出さないので、隣に数を書く。 */
  let { ratio, tone = null }: { ratio: number; tone?: 'warning' | 'error' | null } = $props();
</script>

<div class={tone} aria-hidden="true"><i style:width="{ratio}%"></i></div>

<style>
  div {
    overflow: hidden;
    height: 3px;
    border-radius: var(--radius-s);
    background: var(--line);
  }

  i {
    display: block;
    height: 100%;
    background: var(--focus);
  }

  .warning i {
    background: var(--warn);
  }

  .error i {
    background: var(--err);
  }
</style>
