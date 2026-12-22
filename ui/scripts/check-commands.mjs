import { compareCommands, compareShapes, invocations, rustCommands, SHAPES } from './commands.mjs';
import { files, finish, read } from './repo.mjs';

const calls = files(/^ui\/src\/adapters\/tauri\/.*\.ts$/).flatMap(({ path, text }) => invocations(path, text));
finish([...compareCommands(rustCommands(read('apps/desktop/src/commands.rs')), calls), ...compareShapes(SHAPES, read)]);
