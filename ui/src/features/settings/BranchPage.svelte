<script lang="ts">
  import { untrack } from 'svelte';
  import { BranchList } from '../../app/branch-list.svelte.ts';
  import { getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import ComboField from '../../components/ComboField.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { Project } from '../../domain/workspace.ts';
  import NamingRow from './NamingRow.svelte';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** タスクのブランチの起点と、名前の決まり。project が null なら、どのプロジェクトでも同じもの。 */
  let { project }: { project: Project | null } = $props();
  const t = getTranslate();
  const settings = getSettings();
  const workspace = getWorkspace();
  const branches = new BranchList(workspace);
  /** 決めていないときに使うもの */
  let usual = $state('');
  $effect(() => {
    if (!project) return;
    const { id } = project;
    untrack(() => void branches.load(id));
    usual = '';
    void workspace.defaultBase(id).then((name) => {
      if (id === project?.id) usual = name;
    });
  });
  const base = $derived((project ? settings.config.projects[project.path] : undefined)?.base ?? '');
  /** 打っている途中のもの */
  let typed = $state<string | null>(null);
  async function setBase(name: string) {
    if (!project) return;
    const own = name.trim() === usual ? '' : name.trim();
    if (own !== base) await settings.setOwn(project.id, 'changes.base', own || null);
    typed = null;
  }
</script>

<!-- 1 つ目の枠は、「ワークツリー」のページと同じ高さにする（切り替えても、命名規則の位置が変わらないように） -->
<Section title={t('settings-section-source')}>
  <Row label={t('settings-worktree-base')} detail={t('settings-worktree-base-detail')}>
    {#snippet wide()}
      {#if project}
        <ComboField inline wide label={t('settings-worktree-base')} bind:value={() => typed ?? (base || usual), (name) => (typed = name)} placeholder={t('task-base-example')} note={branches.state === 'fetching' ? t('task-base-fetching') : branches.state === 'stale' ? t('task-base-stale') : undefined} loading={branches.state === 'fetching'} onopen={() => void branches.refresh()} options={branches.all.map(({ name }) => ({ value: name }))} commit={(name) => void setBase(name)} />
      {:else}
        <!-- プロジェクトに無いブランチなら、そのプロジェクトのデフォルトのブランチになる -->
        <ValueField wide label={t('settings-worktree-base')} placeholder={t('task-base-example')} value={settings.config.changes.base} commit={(base) => settings.set('changes', { base })} />
      {/if}
    {/snippet}
  </Row>
</Section>
<Section title={t('settings-section-naming')}>
  <NamingRow {project} item="branch_naming" example={t('settings-naming-branch-example')} />
</Section>
