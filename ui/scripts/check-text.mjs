import { files, finish } from './repo.mjs';
import { markupProse, scriptProse } from './text.mjs';

const markup = files(/\.(svelte|html)$/).flatMap(({ path, text }) => markupProse(path, text));
const scripts = files(/^(ui\/src|plugins)\/.*\.(svelte|ts)$/).flatMap(({ path, text }) => scriptProse(path, text));
finish([...markup, ...scripts]);
