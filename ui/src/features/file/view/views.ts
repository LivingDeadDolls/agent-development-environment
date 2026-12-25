import type { Component } from 'svelte';
import type { Viewer } from '../../../domain/view.ts';
import type { ViewProps } from './props.ts';

/** 見せ方 → 画面。大きいものがあるので、使うときに読み込む。find は、中を探せるものだけ（⌘F）。 */
export const views: Record<Viewer, () => Promise<{ default: Component<ViewProps, { find?: () => void }> }>> = {
  image: () => import('./ImageView.svelte'),
  media: () => import('./MediaView.svelte'),
  pdf: () => import('./PdfView.svelte'),
  page: () => import('./PageView.svelte'),
  markdown: () => import('./MarkdownView.svelte'),
  table: () => import('./TableView.svelte'),
  diagram: () => import('./DiagramView.svelte'),
  notebook: () => import('./NotebookView.svelte'),
  font: () => import('./FontView.svelte'),
  office: () => import('./OfficeView.svelte'),
  rtf: () => import('./OfficeView.svelte'),
  archive: () => import('./ArchiveView.svelte'),
  book: () => import('./BookView.svelte'),
  database: () => import('./DatabaseView.svelte'),
  long: () => import('./LongView.svelte'),
};
