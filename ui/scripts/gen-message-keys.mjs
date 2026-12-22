import { writeFileSync } from 'node:fs';
import { keyTypes, readFtl } from './messages.mjs';
import { read, root } from './repo.mjs';

export const OUT = 'ui/src/domain/message-keys.gen.ts';
export const build = () => keyTypes(readFtl('messages/ja.ftl', read('messages/ja.ftl')).messages);

if (import.meta.main) writeFileSync(root + OUT, build());
