import type { MenuItem } from '../../components/MenuList.svelte';
import type { Side } from '../../domain/layout.ts';
import type { Translate } from '../../domain/translate.ts';

/** どの側に置くかを選ぶメニュー。 */
export const sides = (t: Translate, act: (side: Side) => void): MenuItem[] => [
  { label: t('side-right'), icon: 'panel-right', onclick: () => act('right') },
  { label: t('side-left'), icon: 'panel-left', onclick: () => act('left') },
  { label: t('side-down'), icon: 'panel-down', onclick: () => act('down') },
  { label: t('side-up'), icon: 'panel-up', onclick: () => act('up') },
];
