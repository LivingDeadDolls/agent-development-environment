<script lang="ts">
  import { onMount } from 'svelte';
  import { getProjects, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import TextField from '../../components/TextField.svelte';

  /** 新しいフォルダを置く場所。打ち込むか、フォルダを選んでもらう。 */
  let { value = $bindable() }: { value: string } = $props();
  const t = getTranslate();
  const projects = getProjects();
  const workspace = getWorkspace();
  const fail = (e: unknown) => void (workspace.error = toMessage(e));

  onMount(() => void projects.port.usualPlace().then((place) => (value ||= place), fail));
  const choose = () => void projects.port.choose().then((place) => (value = place ?? value), fail);
</script>

<div>
  <TextField label={t('project-place')} bind:value />
  <Button label={t('project-place-choose')} onclick={choose} />
</div>

<style>
  div {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-2);
    align-items: end;
  }
</style>
