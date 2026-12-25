<script lang="ts">
  import type { StateCommand } from '@codemirror/state';
  import { getTranslate } from '../../../app/context.ts';
  import IconButton from '../../../components/IconButton.svelte';
  import type { IconName } from '../../../components/icons.ts';
  import Menu from '../../../components/Menu.svelte';
  import { lead, link, reshape, wrap } from './edit.ts';

  /** Markdown を書くときの、よく使う操作。run は、エディターでその操作をする口。 */
  let { run }: { run: (command: StateCommand) => void } = $props();
  const t = getTranslate();
  const marks = $derived<[IconName, string, StateCommand][]>([
    ['bold', t('md-bold'), wrap('**')],
    ['italic', t('md-italic'), wrap('*')],
    ['strike', t('md-strike'), wrap('~~')],
    ['code', t('md-code'), wrap('`')],
    ['link', t('md-link'), link],
  ]);
  const lines = $derived<[string, StateCommand][]>([
    [t('md-h1'), lead('# ')],
    [t('md-h2'), lead('## ')],
    [t('md-h3'), lead('### ')],
    [t('md-list'), lead('- ')],
    [t('md-numbers'), lead('1. ')],
    [t('md-checks'), lead('- [ ] ')],
    [t('md-quote'), lead('> ')],
  ]);
  const table = $derived<[string, StateCommand][]>([
    [t('table-row-below'), reshape('row')],
    [t('table-column-right'), reshape('column')],
    [t('table-row-remove'), reshape('no-row')],
    [t('table-column-remove'), reshape('no-column')],
  ]);
  const items = (all: [string, StateCommand][]) => all.map(([label, command]) => ({ label, onclick: () => run(command) }));
</script>

{#each marks as [icon, label, command] (icon)}<IconButton {icon} size={13} {label} onclick={() => run(command)} />{/each}
<Menu icon="list" label={t('md-lines')} items={items(lines)} />
<Menu icon="table" label={t('table-menu')} items={items(table)} />
