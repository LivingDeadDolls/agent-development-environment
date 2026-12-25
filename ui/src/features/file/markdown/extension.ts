import type { Extension } from '@codemirror/state';
import type { Translate } from '../../../domain/translate.ts';
import { editing } from './edit.ts';
import { look } from './look.ts';

export interface MarkdownOptions {
  t: Translate;
  image: (source: string) => string | null;
  onImage: (image: File) => Promise<string | null>;
}

/** Markdown のファイルを直すときに、エディターに足すもの。rich なら、見た目のまま書く。 */
export const markdownExtension = ({ t, image, onImage }: MarkdownOptions, rich: boolean): Extension => [editing({ t, onImage }), rich ? look({ image, check: t('md-check') }) : []];
export { lead, link, reshape, wrap } from './edit.ts';
