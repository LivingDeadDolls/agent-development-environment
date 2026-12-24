<script lang="ts">
  /** プロジェクトの画像。無いか、壊れていて読めないなら、名前の頭文字。 */
  let { src = null, name }: { src?: string | null; name: string } = $props();
  /** 描けなかった画像 */
  let broken = $state<string | null>(null);
  const shown = $derived(src === broken ? null : src);

  /** 周りの透明な余白の分だけ、画像を大きくする（macOS のアプリのアイコンには余白があり、そのままだと小さく見える）。 */
  function fill(image: HTMLImageElement) {
    const size = 64;
    const context = new OffscreenCanvas(size, size).getContext('2d')!;
    context.drawImage(image, 0, 0, size, size);
    const { data } = context.getImageData(0, 0, size, size);
    let margin = size / 2;
    for (let i = 0; i < size * size; i++) {
      // 薄い影は、余白とみなす
      if (data[i * 4 + 3] < 32) continue;
      const [x, y] = [i % size, Math.floor(i / size)];
      margin = Math.min(margin, x, y, size - 1 - x, size - 1 - y);
    }
    // 何も見えない（変換で消えた）なら、頭文字にする
    if (margin === size / 2) broken = src;
    else image.style.scale = String(size / (size - 2 * margin));
  }
</script>

<span class={{ letter: !shown }} aria-hidden="true">
  {#if shown}<img src={shown} alt="" draggable="false" onload={(event) => fill(event.currentTarget as HTMLImageElement)} onerror={() => (broken = src)} />{:else}{[...name][0]}{/if}
</span>

<style>
  span {
    display: grid;
    /* 書かないと、縦長の画像の高さに合わせて伸び、下が切れる */
    grid-template: 100% / 100%;
    flex: none;
    place-items: center;
    overflow: hidden;
    box-sizing: border-box;
    width: 20px;
    height: 20px;
    margin-inline-end: var(--space-2);
    border-radius: var(--radius-s);
  }

  .letter {
    border: 1px solid var(--line);
    background: var(--raised);
    color: var(--muted);
    font-size: var(--text-xs);
    font-weight: 600;
    text-transform: uppercase;
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
</style>
