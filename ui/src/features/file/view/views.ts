import type { Component } from 'svelte';
import type { Viewer } from '../../../domain/view.ts';
import type { ViewProps } from './props.ts';

/** 見せ方 → 画面。大きいものがあるので、使うときに読み込む。 */
export const views: Partial<Record<Viewer, () => Promise<{ default: Component<ViewProps> }>>> = {
  image: () => import('./ImageView.svelte'),
  media: () => import('./MediaView.svelte'),
  pdf: () => import('./PdfView.svelte'),
  page: () => import('./PageView.svelte'),
  table: () => import('./TableView.svelte'),
  font: () => import('./FontView.svelte'),
  office: () => import('./OfficeView.svelte'),
};
