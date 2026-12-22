import { OUT, build } from './gen-message-keys.mjs';
import { compare, readFtl } from './messages.mjs';
import { files, finish, productStrings, read } from './repo.mjs';

const BASE = 'messages/ja.ftl';
const BRAND = 'messages/brand.ftl';

const tables = files(/^messages\/[^/]+\.ftl$/).map(({ path, text }) => readFtl(path, text));
const brand = tables.find((t) => t.path === BRAND);
const languages = tables.filter((t) => t !== brand).sort((a, b) => Number(b.path === BASE) - Number(a.path === BASE));

const problems = [...tables.flatMap((t) => t.problems), ...compare(languages, brand, productStrings())];
if (read(OUT) !== build()) problems.push(`${OUT} が古い。\`mise run gen\` で作り直す`);
finish(problems);
