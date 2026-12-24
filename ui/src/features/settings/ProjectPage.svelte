<script lang="ts">
  import { onMount } from 'svelte';
  import { getAttempt, getPages, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import ProjectImage from '../../components/ProjectImage.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { Project } from '../../domain/workspace.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** プロジェクトの表示名とアイコンと、ブラウザーの、このプロジェクトだけの設定。 */
  let { project }: { project: Project } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  const { port } = getPages();
  const { browser, projects } = $derived(getSettings().config);
  const { id, name, folder_name, icon } = $derived(project);
  const own = $derived(projects[project.path]?.browser);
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
  <Row label={t('settings-project-name')}>
    <ValueField label={t('settings-project-name')} value={name === folder_name ? '' : name} placeholder={folder_name} commit={(typed) => act(() => workspace.renameProject(id, typed))} />
  </Row>
  <Row label={t('settings-project-icon')} detail={icon?.split('/').at(-1) ?? t('settings-project-icon-none')}>
    <div>
      <!-- 設定を開いている間、サイドバーはぼけて見えない -->
      <ProjectImage src={workspace.images[id]} {name} />
      {#if icon}<Button label={t('settings-project-icon-remove')} size="small" onclick={() => void act(() => workspace.resetProjectIcon(id))} />{/if}
      <Button label={t('settings-project-icon-choose')} size="small" onclick={() => void choose()} />
    </div>
  </Row>
  <Row label={t('settings-project-profile')} detail={t('settings-project-profile-detail')}>
    <SelectField
      inline
      label={t('settings-project-profile')}
      bind:value={() => own?.profile ?? null, (profile) => void act(() => port.setOwn(id, 'profile', profile))}
      options={[
        { value: null, label: t('settings-inherit-value', { value: browser.profiles[browser.profile] ?? t('settings-browser-profile-usual') }) },
        { value: '', label: t('settings-browser-profile-usual') },
        ...Object.entries(browser.profiles).map(([value, label]) => ({ value, label })),
      ]}
    />
  </Row>
  <Row label={t('settings-project-automation')} detail={t('settings-browser-automation-detail')}>
    <SelectField
      inline
      label={t('settings-project-automation')}
      bind:value={() => own?.automation ?? null, (on) => void act(() => port.setOwn(id, 'automation', on))}
      options={[
        { value: null, label: t('settings-inherit-value', { value: browser.automation ? t('settings-on') : t('settings-off') }) },
        { value: true, label: t('settings-on') },
        { value: false, label: t('settings-off') },
      ]}
    />
  </Row>
</Section>

<style>
  div {
    display: flex;
    gap: var(--space-2);
    align-items: center;
  }

  p {
    margin: 0 0 var(--space-4);
    color: var(--err);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
