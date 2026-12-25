<script lang="ts" module>
  import type { Mark } from '../domain/sketch.ts';

  export type SketchTool = Mark['tool'] | 'eraser';
</script>

<script lang="ts">
  import { sketchPath, type Point } from '../domain/sketch.ts';

  /** 画像の上に書き込む所。書いたものは marks に入り、finish で、画像に重ねて 1 枚にする。label は、文字を打つ欄の名前。 */
  interface Props {
    url: string;
    alt: string;
    label: string;
    tool: SketchTool;
    marks: Mark[];
    onChange: (marks: Mark[]) => void;
  }
  let { url, alt, label, tool, marks, onChange }: Props = $props();

  /** どんな画像の上でも目立つ色 */
  const COLOR = '#ff2d55';
  /** 見えている大きさでの、文字と線（px） */
  const [LETTER, LINE] = [18, 3];

  let paper: HTMLDivElement;
  let image: HTMLImageElement;
  let size = $state({ width: 1, height: 1 });
  /** 画面の 1px が、画像の何画素か。見える太さを、画像の大きさに関わらず同じにする */
  let thick = $state(1);
  let drawing = $state.raw<Mark | null>(null);
  /** 文字を打っている所 */
  let typing = $state<{ at: Point; text: string } | null>(null);

  function measure() {
    size = { width: image.naturalWidth, height: image.naturalHeight };
    thick = image.naturalWidth / Math.max(1, image.clientWidth);
  }

  /** 画像の画素で */
  function point({ clientX, clientY }: PointerEvent): Point {
    const { left, top, width, height } = image.getBoundingClientRect();
    return [Math.round(((clientX - left) / width) * size.width), Math.round(((clientY - top) / height) * size.height)];
  }

  function onpointerdown(event: PointerEvent) {
    if (event.button !== 0 || event.target instanceof HTMLInputElement) return;
    event.preventDefault();
    write();
    const at = point(event);
    if (tool === 'eraser') return;
    if (tool === 'text') return void (typing = { at, text: '' });
    paper.setPointerCapture(event.pointerId);
    drawing = { tool, points: [at, at], text: '' };
  }
  function onpointermove(event: PointerEvent) {
    // 離したことが、届かないことがある
    if (!drawing || !event.buttons) return;
    const at = point(event);
    drawing = { ...drawing, points: drawing.tool === 'pen' ? [...drawing.points, at] : [drawing.points[0]!, at] };
  }
  function onpointerup() {
    if (drawing) onChange([...marks, drawing]);
    drawing = null;
  }

  /** 打った文字を、書き込む */
  function write() {
    const text = typing?.text.trim();
    if (typing && text) onChange([...marks, { tool: 'text', points: [typing.at], text }]);
    typing = null;
  }

  function onkeydown(event: KeyboardEvent) {
    // 日本語の変換を確定する Enter や、やめる Escape
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === 'Escape') typing = null;
    else if (event.key === 'Enter') write();
    else return;
    event.preventDefault();
    event.stopPropagation();
  }

  export async function finish(): Promise<Blob> {
    write();
    const canvas = new OffscreenCanvas(size.width, size.height);
    const pen = canvas.getContext('2d')!;
    pen.drawImage(image, 0, 0);
    Object.assign(pen, { strokeStyle: COLOR, fillStyle: COLOR, lineWidth: LINE * thick, lineCap: 'round', lineJoin: 'round', font: `600 ${LETTER * thick}px system-ui` });
    for (const mark of marks) {
      if (mark.tool === 'text') pen.fillText(mark.text, ...mark.points[0]!);
      else pen.stroke(new Path2D(sketchPath(mark, thick)));
    }
    return canvas.convertToBlob({ type: 'image/png' });
  }
</script>

<svelte:window onresize={measure} />
<div bind:this={paper} class={{ erasing: tool === 'eraser' }} role="presentation" style:--color={COLOR} style:--line={LINE * thick} style:--letter="{LETTER * thick}px" {onpointerdown} {onpointermove} {onpointerup}>
  <img bind:this={image} src={url} {alt} draggable="false" onload={measure} />
  <svg viewBox="0 0 {size.width} {size.height}">
    {#each [...marks, ...(drawing ? [drawing] : [])] as mark, i (i)}
      <!-- 消しゴムは、押した線 1 つを消す -->
      <g role="presentation" onpointerdown={() => tool === 'eraser' && onChange(marks.filter((one) => one !== mark))}>
        {#if mark.tool === 'text'}
          <text x={mark.points[0]![0]} y={mark.points[0]![1]}>{mark.text}</text>
        {:else}
          <path class="hit" d={sketchPath(mark, thick)} /><path d={sketchPath(mark, thick)} />
        {/if}
      </g>
    {/each}
  </svg>
  {#if typing}
    <!-- svelte-ignore a11y_autofocus -->
    <input autofocus aria-label={label} bind:value={typing.text} style:left="{(typing.at[0] / size.width) * 100}%" style:top="{(typing.at[1] / size.height) * 100}%" style:font-size="{LETTER}px" onblur={write} {onkeydown} />
  {/if}
</div>

<style>
  div {
    position: relative;
    width: fit-content;
    max-width: 100%;
    max-height: 100%;
    margin: auto;
    cursor: crosshair;
    touch-action: none;
  }

  .erasing {
    cursor: default;
  }

  img {
    display: block;
    max-width: 100%;
    max-height: 100cqh;
  }

  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }

  path {
    fill: none;
    stroke: var(--color);
    stroke-linecap: round;
    stroke-linejoin: round;
    stroke-width: var(--line);
    pointer-events: none;
  }

  /* 細い線も、消しゴムで押しやすいように */
  .hit {
    stroke: transparent;
    stroke-width: calc(var(--line) * 5);
    pointer-events: stroke;
  }

  text {
    fill: var(--color);
    font-family: system-ui;
    font-size: var(--letter);
    font-weight: 600;
  }

  input {
    position: absolute;
    min-width: 120px;
    transform: translateY(-1lh);
    border: 1px dashed currentcolor;
    outline: none;
    background: var(--bg);
    color: var(--fg);
    font-family: system-ui;
    font-weight: 600;
  }
</style>
