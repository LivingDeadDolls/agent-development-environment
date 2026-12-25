<script lang="ts">
  import { getAttempt, getHost, getQuicks, getSettings, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import Menu from '../../components/Menu.svelte';
  import type { QuickText } from '../../domain/quick.ts';
  import type { Project } from '../../domain/workspace.ts';
  import QuickDialog from './QuickDialog.svelte';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** よく使うコマンドの登録。project は、設定の対象（null なら、すべてのプロジェクトで使うもの）。 */
  let { project }: { project: Project | null } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const host = getHost();
  const settings = getSettings();
  const quicks = getQuicks();
  const commands = $derived((project ? settings.config.projects[project.path]?.commands : settings.config.commands) ?? {});
  const all = $derived(Object.entries(commands).map(([name, { run, to = '' }]): QuickText => ({ name, run, to })));
  /** 書き換えているもの。名前が空なら、新しく足す */
  let editing = $state.raw<QuickText | null>(null);
  /** 削除してよいかを確かめているものの名前 */
  let removing = $state('');
</script>

<Section>
  {#each all as quick (quick.name)}
    <Row label={quick.name} item="quick.{quick.name}" detail={quick.run.trim().split('\n')[0]}>
      <Menu
        label={t('settings-quick-menu', { name: quick.name })}
        items={[
          { label: t('settings-quick-edit'), onclick: () => (editing = quick) },
          { label: t('settings-quick-copy'), onclick: () => host.copy(quick.run) },
          { label: t('settings-quick-remove'), onclick: () => (removing = quick.name) },
        ]}
      />
    </Row>
  {/each}
  <Row label={t('settings-quick-add')} detail={t('settings-quick-add-detail')}>
    <Button label={t('settings-quick-add-open')} size="small" onclick={() => (editing = { name: '', run: '', to: '' })} />
  </Row>
</Section>

{#if editing}<QuickDialog quick={editing} names={Object.keys(commands)} project={project?.id ?? null} onClose={() => (editing = null)} />{/if}
{#if removing}
  <Dialog title={t('settings-quick-remove-title', { name: removing })} submit={t('settings-quick-remove-submit')} cancel={t('dialog-cancel')} danger run={() => attempt(() => quicks.port.remove(removing, project?.id ?? null))} onClose={() => (removing = '')}>
    {t('settings-quick-remove-detail')}
  </Dialog>
{/if}
