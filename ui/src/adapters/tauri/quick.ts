import { invoke } from '@tauri-apps/api/core';
import type { QuickText } from '../../domain/quick.ts';
import type { QuickPort } from '../../ports/quick.ts';

/** CLI と同じ名前と引数で頼む（crates/app-core/src/commands/quick.rs）。許すことだけは、CLI からはできない。 */
const ask = <T = void>(id: string, args: object) => invoke<T>('run_command', { id, args });
/** 知らない引数は断られるので、要るものだけにする */
const text = ({ name, run, to }: QuickText) => ({ name, run, to });

export const tauriQuick: QuickPort = {
  list: (task) => ask('quick.list', { task }),
  run: (task, name) => ask('quick.run', { task, name, front: true }),
  allow: (task, { name, run, to }) => invoke('allow_quick', { task, name, run, to }),
  set: (quick, project, was) => ask('quick.set', { ...text(quick), project, was }),
  remove: (name, project) => ask('quick.remove', { name, project }),
};
