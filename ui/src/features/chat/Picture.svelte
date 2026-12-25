<script lang="ts">
  import type { Snippet } from 'svelte';
  import { getTranslate } from '../../app/context.ts';
  import { getRoom } from './room.svelte.ts';

  /** 会話の中の画像。押すと、大きく見られる。path は、作業フォルダのファイルなら、そのパス。読めなければ、instead（無ければ、出せないこと）を出す。 */
  let { src, name = '', path = '', instead }: { src: string; name?: string; path?: string; instead?: Snippet } = $props();
  const t = getTranslate();
  const room = getRoom();
  let failed = $state(false);

  /** 前後に移れるように、同じ会話に出ている画像も一緒に渡す */
  function open(event: MouseEvent) {
    // リンクの付いた画像でも、大きく見せるだけにする
    event.preventDefault();
    event.stopPropagation();
    const { currentTarget } = event;
    const own = (currentTarget as Element).querySelector('img')!;
    const images = [...(own.closest('[data-pictures]') ?? own.parentElement!).querySelectorAll<HTMLImageElement>('img[data-path]')];
    if (room) room.pictures = { all: images.map(({ src, alt, dataset }) => ({ src, name: alt, path: dataset.path! })), at: images.indexOf(own) };
  }
</script>

{#if failed && instead}{@render instead()}{:else if failed}<span>{t('chat-content-other', { kind: t('picture-label') })}</span>{:else}<button type="button" tabindex="0" aria-label={name || t('picture-label')} onclick={open}><img {src} alt={name} data-path={path} loading="lazy" draggable="false" onerror={() => (failed = true)} /></button>{/if}

<style>
  span {
    color: var(--muted);
  }

  button {
    display: inline-block;
    max-width: 100%;
    border-radius: var(--radius-m);
    vertical-align: middle;
    cursor: zoom-in;
  }

  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }

  img {
    display: block;
    max-width: 100%;
    max-height: 320px;
    border-radius: var(--radius-m);
    /* 画面と同じ色の画像の端が分かるように */
    outline: 1px solid var(--line);
    outline-offset: -1px;
    background: var(--bg);
  }
</style>
