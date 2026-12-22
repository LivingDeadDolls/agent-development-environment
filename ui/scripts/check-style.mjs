import { files, finish } from './repo.mjs';
import { styleProblems } from './style.mjs';

finish(files(/^ui\/src\/.*\.svelte$/).flatMap(({ path, text }) => styleProblems(path, text)));
