<script lang="ts">
  import { onMount } from 'svelte';
  import { getHost, getProjects, getSettings, getTranslate } from '../../app/context.ts';

  /** サイドバーの上に Finder からフォルダを持って来ている間だけ見える、落とす所。 */
  const t = getTranslate();
  const host = getHost();
  const projects = getProjects();
  const settings = getSettings();
  let zone: HTMLElement;
  let over = $state(false);

  /** その所が、サイドバーの上か（ダイアログを出している間は、ダイアログの上） */
  function inside(x: number, y: number): boolean {
    // 所は、拡大する前の px で届く
    const zoom = settings.config.appearance.zoom / 100;
    return !!zone.parentElement?.contains(document.elementFromPoint(x / zoom, y / zoom));
  }
  onMount(() => host.onDrag((at) => (over = at !== null && inside(at.x, at.y))));
  // ファイルでないもの（文字やリンク）を落としたときは、空で届く
  onMount(() =>
    host.onDrop((paths, x, y) => {
      over = false;
      if (paths.length && inside(x, y)) void projects.drop(paths);
    }),
  );
</script>

<p bind:this={zone} class={{ over }} aria-hidden={!over}>{t('project-drop')}</p>

<style>
  p {
    position: absolute;
    /* 左上には、窓のボタンがある */
    inset: 39px var(--space-2) var(--space-2);
    z-index: 1;
    display: grid;
    place-items: center;
    visibility: hidden;
    margin: 0;
    padding: var(--space-4);
    border: 2px dashed var(--focus);
    border-radius: var(--radius-l);
    background: var(--panel);
    font-size: var(--text-m);
    text-align: center;
    text-wrap: balance;
  }

  .over {
    visibility: visible;
  }
</style>
