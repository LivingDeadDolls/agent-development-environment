<script lang="ts">
  /** 終わるのを待っている間の、回り続ける輪。label は読み上げの名前。動いていることを知らせるものなので、アニメーションの設定がオフでも回る（app.css の spinner）。 */
  let { label, size = 14 }: { label: string; size?: number } = $props();
</script>

<span class="spinner" role="img" aria-label={label} style:width="{size}px" style:height="{size}px"></span>

<style>
  span {
    display: block;
    flex: none;
    box-sizing: border-box;
    border: 2px solid color-mix(in srgb, var(--accent) 25%, transparent);
    border-block-start-color: var(--accent);
    border-radius: 50%;
    animation: turn 0.8s linear infinite;
  }

  @keyframes turn {
    to {
      rotate: 1turn;
    }
  }
</style>
