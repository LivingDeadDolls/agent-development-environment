import { writeFileSync } from 'node:fs';
import { readFtl, rustPhrases, tsCalls } from './messages.mjs';
import { read, root } from './repo.mjs';

const SOURCE = 'messages/ja.ftl';

/** 文言の表から作るファイル（パス → 中身）。 */
export function generate() {
  const { messages } = readFtl(SOURCE, read(SOURCE));
  return { 'ui/src/domain/messages.gen.ts': tsCalls(messages), 'crates/app-core/src/phrases.gen.rs': rustPhrases(messages) };
}

if (import.meta.main) for (const [path, text] of Object.entries(generate())) writeFileSync(root + path, text);
