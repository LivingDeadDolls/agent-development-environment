<script lang="ts">
  /** 終わるのを待っている間の、回り続ける輪。label は読み上げの名前で、隣に文があるなら書かない。動いていることを知らせるものなので、アニメーションの設定がオフでも回る（app.css の spinner）。 */
  let { label, size = 14 }: { label?: string; size?: number } = $props();
</script>

<span class="spinner" role={label ? 'img' : undefined} aria-label={label} aria-hidden={!label} style:width="{size}px" style:height="{size}px"></span>

<style>
  span {
    display: block;
    flex: none;
    box-sizing: border-box;
    /* 塗ったボタンの中では、文字の色にする（Button） */
    border: 2px solid color-mix(in srgb, var(--spinner, var(--accent)) 25%, transparent);
    border-block-start-color: var(--spinner, var(--accent));
    border-radius: 50%;
    animation: turn 0.8s linear infinite;
  }

  @keyframes turn {
    to {
      rotate: 1turn;
    }
  }
</style>
