<script lang="ts">
  import { getTranslate, getWorkspace } from '../../app/context.ts';
  import Menu from '../../components/Menu.svelte';
  import type { MenuItem } from '../../components/MenuList.svelte';
  import { projectLabel, type CardItem, type Filter, type View } from '../../domain/workspace.ts';

  /** 一覧の見せ方（まとめ方・並べ方・絞り込み・カードに出すもの）を選ぶメニュー。 */
  let { onFoldAll }: { onFoldAll: (folded: boolean) => void } = $props();
  const t = getTranslate();
  const workspace = getWorkspace();
  const { view } = workspace;
  const projects = $derived(workspace.board.projects);

  /** 1 つを選ぶもの */
  const one = <K extends 'group' | 'sort' | 'projectSort'>(key: K, choices: [View[K], string][]): MenuItem[] => choices.map(([value, label]) => ({ label, selected: view.now[key] === value, onclick: () => view.change({ [key]: value }) }));
  /** 入っていれば外し、無ければ足す */
  const turned = <T,>(all: T[], one: T): T[] => (all.includes(one) ? all.filter((other) => other !== one) : [...all, one]);
  const filter = (value: Filter, label: string): MenuItem => ({ label, keep: true, selected: view.now.filters.includes(value), onclick: () => view.change({ filters: turned(view.now.filters, value) }) });
  const item = (value: CardItem, label: string): MenuItem => ({ label, keep: true, selected: view.now.items.includes(value), onclick: () => view.change({ items: turned(view.now.items, value) }) });

  const items = $derived<MenuItem[]>([
    { label: t('view-group'), submenu: one('group', [['project', t('view-group-project')], ['state', t('view-group-state')], ['none', t('view-group-none')]]) },
    { label: t('view-sort'), submenu: one('sort', [['manual', t('view-sort-manual')], ['name', t('view-sort-name')], ['recent', t('view-sort-recent')], ['attention', t('view-sort-attention')]]) },
    ...(view.now.group === 'project' ? [{ label: t('view-projects-sort'), submenu: one('projectSort', [['manual', t('view-sort-manual')], ['recent', t('view-sort-recent')]]) }] : []),
    { label: t('view-filter'), lined: true, submenu: [filter('attention', t('view-filter-attention')), filter('running', t('view-filter-running')), filter('worktree', t('view-filter-worktree')), filter('mine', t('view-filter-mine'))] },
    {
      label: t('view-projects'),
      submenu: projects.map((project) => ({ label: projectLabel(project, projects), keep: true, selected: !view.now.hiddenProjects.includes(project.id), onclick: () => view.change({ hiddenProjects: turned(view.now.hiddenProjects, project.id) }) })),
    },
    {
      label: t('view-items'),
      lined: true,
      submenu: [
        item('state', t('task-state')),
        item('note', t('task-note-label')),
        item('agents', t('view-item-agents')),
        item('plugins', t('view-item-plugins')),
        item('branch', t('view-item-branch')),
        item('ports', t('view-item-ports')),
        item('time', t('view-item-time')),
      ],
    },
    { label: t('view-compact'), keep: true, selected: view.now.compact, onclick: () => view.change({ compact: !view.now.compact }) },
    { label: t('view-fold-all'), lined: true, onclick: () => onFoldAll(true) },
    { label: t('view-unfold-all'), onclick: () => onFoldAll(false) },
  ]);
</script>

<Menu icon="sliders" label={t('view-menu')} {items} />
