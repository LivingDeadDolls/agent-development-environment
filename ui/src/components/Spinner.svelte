<script lang="ts">
  /** 終わるのを待っている間の、回り続ける輪。どこでも同じ大きさ。label は読み上げの名前で、隣に文があるなら書かない。動いていることを知らせるものなので、アニメーションの設定がオフでも回る（app.css の spinner）。 */
  let { label }: { label?: string } = $props();

  /** 画面の画素にそろえる。半端な所にあると、回る中心がずれて、揺れて見える。隣の文字の長さが変わるとずれるので、1 周ごとに見直す */
  function settle(box: HTMLElement) {
    const { x, y } = box.getBoundingClientRect();
    const [left = 0, top = 0] = box.style.translate.split(' ').map(parseFloat).map((n) => n || 0);
    const off = (at: number) => Math.round(at * devicePixelRatio) / devicePixelRatio - at;
    box.style.translate = `${off(x - left)}px ${off(y - top)}px`;
  }
</script>

<span class="box" role={label ? 'img' : undefined} aria-label={label} aria-hidden={!label} {@attach settle} onanimationiteration={(event) => settle(event.currentTarget)}><span class="spinner"></span></span>

<style>
  span {
    display: block;
    flex: none;
    box-sizing: border-box;
    width: 12px;
    height: 12px;
  }

  /* 1 秒で 1 回転を、12 コマで進める */
  .spinner {
    /* 塗ったボタンの中では、文字の色にする（Button） */
    border: 1.75px solid color-mix(in srgb, var(--spinner, var(--accent)) 25%, transparent);
    border-block-start-color: var(--spinner, var(--accent));
    border-radius: 50%;
    animation: turn 1s steps(12) infinite;
  }

  @keyframes turn {
    to {
      rotate: 1turn;
    }
  }
</style>
