<script lang="ts">
  import { getFiles, getFormat, getTranslate } from '../../../app/context.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import { baseName } from '../../../domain/document.ts';
  import Frame from './Frame.svelte';
  import type { ViewProps } from './props.ts';
  import Unshown from './Unshown.svelte';

  /** Word・Excel・PowerPoint・Pages などの文書。macOS の「クイックルック」が作った HTML か PDF を見せる。 */
  let { task, file, url, focused }: ViewProps = $props();
  const t = getTranslate();
  const format = getFormat();
  const { port } = getFiles();
  // 外で書き換えられると url が替わるので、作り直す
  const made = $derived((void url, port.convert(task, file.path)));
  const reason = (e: unknown) => {
    const { key, args } = toMessage(e);
    return format(key, args);
  };
</script>

{#await made}
  <p>{t('office-wait')}</p>
{:then { url: src, plain }}
  <Frame {src} label={baseName(file.path)} {focused} {plain} />
{:catch e}
  <Unshown {task} path={file.path} reason={reason(e)} />
{/await}

<style>
  p {
    display: grid;
    flex: 1;
    place-items: center;
    margin: 0;
    padding: var(--space-4);
    color: var(--muted);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    text-align: center;
  }
</style>
