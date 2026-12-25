<script lang="ts">
  import { getHost, getTranslate } from '../../app/context.ts';
  import CodeText from '../../components/CodeText.svelte';
  import Markdown from '../../components/Markdown.svelte';
  import { steady } from '../../domain/unfinished.ts';
  import { shownAt } from '../../domain/view.ts';
  import Picture from './Picture.svelte';
  import { getRoom, nearness } from './room.svelte.ts';

  /** エージェントの書いた文（Markdown）。writing は、まだ続きが届いている途中か。 */
  let { text, writing = false, openLink }: { text: string; writing?: boolean; openLink: (href: string) => void } = $props();
  const t = getTranslate();
  const host = getHost();
  const room = getRoom();
  let box = $state<HTMLDivElement>();
  const near = nearness(() => box);
</script>

<div bind:this={box}>
  <Markdown text={writing ? steady(text) : text} copy={t('chat-copy')} onLink={openLink} onCopy={host.copy}>
    {#snippet code(lang, text)}<CodeText {lang} {text} near={near()} />{/snippet}
    <!-- 外の画像は、読むだけで、書かれた URL に中身が伝わることがある。リンクのままにする -->
    {#snippet image(href, text, _, link)}
      {const found = $derived(room && shownAt(room.task, href))}
      {#if found}{#key found.url}<Picture src={found.url} path={found.path} name={text} instead={link} />{/key}{:else}{@render link()}{/if}
    {/snippet}
  </Markdown>
</div>
