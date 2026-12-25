<script lang="ts">
  import { onMount } from 'svelte';
  import { getAttempt, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import ProjectImage from '../../components/ProjectImage.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import TextArea from '../../components/TextArea.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { Project } from '../../domain/workspace.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** プロジェクトの表示名とアイコン、保存したときに整える道具と、ブラウザーの、このプロジェクトだけの設定。 */
  let { project }: { project: Project } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  const { id, name, folder_name, icon, path } = $derived(project);
  const settings = getSettings();
  const { browser, projects } = $derived(settings.config);
  const own = $derived(projects[path]);
  const shared = $derived(settings.config.changes.message_note);
  const format = $derived(own?.format ?? '');
  /** 打っている途中のもの */
  let typed = $state<string | null>(null);
  async function keepFormat() {
    if (typed !== null && typed.trim() !== format.trim()) await settings.setOwn(id, 'editor.format', typed.trim());
    typed = null;
  }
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
  <Row label={t('settings-project-folder')} detail={project.path}>
    <Button label={t('settings-project-folder-choose')} size="small" onclick={() => void act(() => workspace.relocateProject(id))} />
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
      bind:value={() => own?.browser.profile ?? null, (profile) => void settings.setOwn(id, 'browser.profile', profile)}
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
      bind:value={() => own?.browser.automation ?? null, (on) => void settings.setOwn(id, 'browser.automation', on)}
      options={[
        { value: null, label: t('settings-inherit-value', { value: browser.automation ? t('settings-on') : t('settings-off') }) },
        { value: true, label: t('settings-on') },
        { value: false, label: t('settings-off') },
      ]}
    />
  </Row>
</Section>
<Section title={t('settings-page-changes')}>
  <Row label={t('settings-project-message')} detail={t('settings-message-note-detail')}>
    <ValueField label={t('settings-project-message')} value={own?.message_note ?? ''} placeholder={t('settings-inherit-value', { value: shared || t('settings-none') })} commit={(typed) => act(() => settings.setOwn(id, 'changes.message_note', typed))} />
  </Row>
</Section>
<Section title={t('settings-format')}>
  <div class="rules" data-item={t('settings-format')}>
    <TextArea label={t('settings-format')} placeholder={t('settings-format-hint')} bind:value={() => typed ?? format, (text) => (typed = text)} onblur={() => void keepFormat()} />
  </div>
  <p class="note">{t('settings-format-note')}</p>
</Section>

<style>
  div {
    display: flex;
    gap: var(--space-2);
    align-items: center;
  }

  .rules {
    display: block;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
    font-family: Menlo, 'Terminal CJK', monospace;
  }

  .rules:focus-within {
    border-color: var(--focus);
  }

  .note {
    margin-block: var(--space-2) 0;
    color: var(--muted);
  }

  [role='alert'] {
    color: var(--err);
  }

  p {
    margin: 0 0 var(--space-4);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
