<script lang="ts">
  import { tick, type Snippet } from 'svelte';
  import { on } from 'svelte/events';
  import { getTranslate } from '../../../app/context.ts';
  import IconButton from '../../../components/IconButton.svelte';

  /**
   * 絵を、拡大・縮小して見る枠。⌘ を押しながらのスクロールか、ピンチで大きさを変え、ドラッグで動かす。ダブルクリックで、枠に合わせるか実際の大きさ。
   * plain は、透明な所の市松模様を出さない。tools は、右下に足すボタン。
   */
  let { src, alt, plain = false, tools }: { src: string; alt: string; plain?: boolean; tools?: Snippet } = $props();
  const t = getTranslate();
  const [LEAST, MOST] = [0.05, 32];
  let box: HTMLDivElement;
  let size = $state({ width: 0, height: 0 });
  /** 枠の大きさ */
  let room = $state({ width: 0, height: 0 });
  /** 選んだ倍率。null なら、枠に合わせる */
  let chosen = $state<number | null>(null);
  // 小さい絵は、引き伸ばさない
  const fitting = $derived(size.width && room.width ? Math.min(1, room.width / size.width, room.height / size.height) : 1);
  const scale = $derived(chosen ?? fitting);

  /** x と y（枠の中の px）にあるものを動かさずに、倍率を変える */
  async function zoom(next: number | null, x = room.width / 2, y = room.height / 2) {
    const before = scale;
    chosen = next === null ? null : Math.max(LEAST, Math.min(MOST, next));
    const ratio = (chosen ?? fitting) / before;
    const [left, top] = [(box.scrollLeft + x) * ratio - x, (box.scrollTop + y) * ratio - y];
    await tick();
    box.scrollTo(left, top);
  }
  const inBox = ({ clientX, clientY }: MouseEvent): [number, number] => {
    const { left, top } = box.getBoundingClientRect();
    return [clientX - left, clientY - top];
  };

  /** ピンチを始めたときの倍率 */
  let started = 1;
  // 既定の動き（画面全体の拡大とスクロール）を止めるので、passive にしない
  const listen = (el: HTMLElement) => {
    const stops = [
      on(
        el,
        'wheel',
        (event) => {
          if (!event.metaKey && !event.ctrlKey) return;
          event.preventDefault();
          void zoom(scale * Math.exp(-event.deltaY / 200), ...inBox(event));
        },
        { passive: false },
      ),
      on(el, 'gesturestart' as 'click', (event) => {
        event.preventDefault();
        started = scale;
      }),
      on(el, 'gesturechange' as 'click', (event) => {
        event.preventDefault();
        // WebKit だけのもので、標準の型には無い
        void zoom(started * (event as unknown as { scale: number }).scale, ...inBox(event));
      }),
    ];
    return () => stops.forEach((stop) => stop());
  };

  let grabbed: { x: number; y: number } | null = null;
  function onpointermove({ clientX, clientY, buttons }: PointerEvent) {
    if (!grabbed || !(buttons & 1)) return void (grabbed = null);
    box.scrollBy(grabbed.x - clientX, grabbed.y - clientY);
    grabbed = { x: clientX, y: clientY };
  }
</script>

<div class="frame">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    bind:this={box}
    class={['box', { plain }]}
    bind:clientWidth={room.width}
    bind:clientHeight={room.height}
    {@attach listen}
    onpointerdown={({ clientX: x, clientY: y, button }) => button === 0 && (grabbed = { x, y })}
    {onpointermove}
    ondblclick={(event) => void zoom(chosen === null ? 1 : null, ...inBox(event))}
  >
    <img
      {src}
      {alt}
      draggable="false"
      style:width={size.width ? `${size.width * scale}px` : undefined}
      class={{ sharp: scale > 3 }}
      onload={({ currentTarget: img }) => (size = { width: (img as HTMLImageElement).naturalWidth, height: (img as HTMLImageElement).naturalHeight })}
    />
  </div>
  <div class="tools">
    {#if size.width}<span>{t('zoom-size', size)}</span>{/if}
    <IconButton icon="minus" label={t('zoom-out')} onclick={() => void zoom(scale / 1.25)} />
    <span class="scale">{t('zoom-scale', { percent: Math.round(scale * 100) })}</span>
    <IconButton icon="plus" label={t('zoom-in')} onclick={() => void zoom(scale * 1.25)} />
    <IconButton icon={chosen === null ? 'expand' : 'collapse'} label={chosen === null ? t('zoom-actual') : t('zoom-fit')} onclick={() => void zoom(chosen === null ? 1 : null)} />
    {@render tools?.()}
  </div>
</div>

<style>
  .frame {
    position: relative;
    display: flex;
    flex: 1;
    min-width: 0;
    min-height: 0;
  }

  .box {
    display: grid;
    flex: 1;
    overflow: auto;
    /* 透明な所が分かるように */
    background: repeating-conic-gradient(color-mix(in srgb, var(--muted) 12%, transparent) 0 25%, transparent 0 50%) 0 0 / 16px 16px;
  }

  .plain {
    background: none;
  }

  img {
    margin: auto;
  }

  /* 大きくしたときは、1 画素ずつが見えるように */
  .sharp {
    image-rendering: pixelated;
  }

  .tools {
    position: absolute;
    right: var(--space-3);
    bottom: var(--space-3);
    display: flex;
    gap: 2px;
    align-items: center;
    padding: 2px var(--space-1) 2px var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--panel);
    box-shadow: var(--shadow-float);
    color: var(--muted);
    font-size: var(--text-s);
    font-variant-numeric: tabular-nums;
  }

  .scale {
    min-width: 40px;
    text-align: center;
  }
</style>
