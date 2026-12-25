<script lang="ts">
  import { onMount } from 'svelte';
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import FileField from '../../components/FileField.svelte';
  import ProjectImage from '../../components/ProjectImage.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { Project } from '../../domain/workspace.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** プロジェクトの表示名とアイコン。 */
  let { project }: { project: Project } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  const { id, name, folder_name, icon } = $derived(project);
  let error = $state<string | null>(null);
  /** 頼んだ順に行うための列（大きな写真は、選んだ後の変換に時間がかかる） */
  let turn = Promise.resolve();
  const act = (what: () => Promise<void>) => (turn = turn.then(async () => void (error = await attempt(what))));
  /** 画像を選んでもらっている（選ぶ画面を 2 つ開かないため） */
  let choosing = false;
  async function choose() {
    if (choosing) return;
    choosing = true;
    await act(() => workspace.chooseProjectIcon(id));
    choosing = false;
  }
  // サイドバーで絞り込んでいると、まだ読まれていないことがある
  onMount(() => void workspace.loadImage(id));
</script>

{#if error}<p role="alert">{error}</p>{/if}
<Section>
  <Row label={t('settings-project-name')} detail={t('settings-project-name-detail')}>
    <ValueField label={t('settings-project-name')} value={name === folder_name ? '' : name} placeholder={folder_name} commit={(typed) => act(() => workspace.renameProject(id, typed))} />
  </Row>
  <Row label={t('settings-project-icon')} detail={t('settings-project-icon-detail')}>
    <FileField
      label={t('settings-project-icon')}
      value={icon?.split('/').at(-1) ?? ''}
      placeholder={t('settings-project-icon-none')}
      chooseLabel={t('settings-project-icon-choose')}
      clearLabel={t('settings-project-icon-remove')}
      onchoose={() => void choose()}
      onclear={() => void act(() => workspace.resetProjectIcon(id))}
    >
      <!-- 設定を開いている間、サイドバーはぼけて見えない -->
      <ProjectImage src={workspace.images[id]} {name} />
    </FileField>
  </Row>
</Section>

<style>
  p {
    margin: 0 0 var(--space-4);
    color: var(--err);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
