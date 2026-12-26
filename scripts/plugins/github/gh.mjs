// 決まった返事をする、偽の gh。本物の GitHub には何も送らない。使い方: node gh.mjs <フォルダ> <gh の引数…>（prepareGh が、これを呼ぶスクリプトを作る）
// フォルダの state.json が、GitHub の側にあるもの。書き込みを頼まれると変わる。届いた頼みは、全部 asked.jsonl に残す。
import { appendFileSync, chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { first } from './github.mjs';

const text = (path) => (existsSync(path) ? readFileSync(path, 'utf8') : '');

/** 偽の gh を置き、その場所を返す。state は、GitHub の側にあるもの（無ければ、github.mjs の初めのもの） */
export function prepareGh(folder, state = first()) {
  mkdirSync(folder, { recursive: true });
  setGitHub(folder, state);
  writeFileSync(join(folder, 'asked.jsonl'), '');
  const program = join(folder, 'gh');
  writeFileSync(program, `#!/bin/sh\nexec '${process.execPath}' '${fileURLToPath(import.meta.url)}' '${folder}' "$@"\n`);
  chmodSync(program, 0o755);
  return program;
}
export const gitHub = (folder) => JSON.parse(text(join(folder, 'state.json')));
export const setGitHub = (folder, state) => writeFileSync(join(folder, 'state.json'), JSON.stringify(state));
/** 届いた頼み。{ args, query, variables } */
export const askedOf = (folder) =>
  text(join(folder, 'asked.jsonl'))
    .split('\n')
    .filter(Boolean)
    .map((line) => JSON.parse(line));
/** 書き込みの頼みだけ。[名前, 中身] */
export const writtenTo = (folder) =>
  askedOf(folder).flatMap(({ args, query, variables }) => {
    const name = /^\s*mutation[^{]*\{\s*(\w+)/.exec(query ?? '')?.[1];
    if (name) return [[name, variables.input]];
    const method = args[args.findIndex((word) => word === '--method' || word === '-X') + 1];
    return args.some((word) => word === '--method' || word === '-X') && method !== 'GET' ? [[`${method} ${args.find((word) => word.startsWith('repos/'))}`, null]] : [];
  });

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [folder, ...args] = process.argv.slice(2);
  const state = gitHub(folder);
  const body = args.includes('--input') ? JSON.parse(readFileSync(0, 'utf8')) : {};
  appendFileSync(join(folder, 'asked.jsonl'), `${JSON.stringify({ args, ...body })}\n`);
  /** 本物と同じ形で返して終わる。GraphQL の errors があると、返事を出したうえで失敗する */
  const reply = (status, content, headers = {}) => {
    const said = typeof content === 'string' ? content : JSON.stringify(content);
    const head = { 'Content-Type': 'application/json; charset=utf-8', 'X-Ratelimit-Limit': 5000, 'X-Ratelimit-Remaining': 4999, 'X-Ratelimit-Reset': 1925167500, ...headers };
    process.stdout.write(`HTTP/2.0 ${status} ${status === 200 ? 'OK' : 'Error'}\r\n${Object.entries(head).map(([name, value]) => `${name}: ${value}\r\n`).join('')}\r\n${said}`);
    const problem = content.errors?.map(({ message }) => message).join('\n') ?? (status === 200 ? null : content.message);
    if (problem) process.stderr.write(`gh: ${problem}\n`);
    process.exitCode = problem ? 1 : 0;
  };
  const fail = (code, message) => {
    process.stderr.write(`${message}\n`);
    process.exitCode = code;
  };
  const errors = (type, message) => reply(200, { data: null, errors: [{ type, message }] });

  const { answer } = await import('./github.mjs');
  if (state.offline) fail(1, 'error connecting to api.github.com\ncheck your internet connection or https://githubstatus.com');
  else if (args[0] === 'auth' && args[1] === 'login') {
    process.stderr.write('! First copy your one-time code: AB12-CD34\nOpen this URL to continue in your web browser: https://github.com/login/device\n');
    // hold がある間は、ブラウザーでの操作を待っているふり
    while (gitHub(folder).hold) await new Promise((done) => setTimeout(done, 50));
    if (state.refuse) fail(1, `error: ${state.refuse}`);
    else writeFileSync(join(process.env.GH_CONFIG_DIR, 'who'), 'example-new');
  } else if (args[0] === 'auth') {
    // 誰でログインしているかは、設定フォルダの who。普段のログインは example-aoi
    const login = process.env.GH_CONFIG_DIR ? text(join(process.env.GH_CONFIG_DIR, 'who')) : 'example-aoi';
    const one = { state: 'success', active: true, host: 'github.com', login, ...(state.expired && { state: 'error', error: 'non-200 OK status code: 401 Unauthorized' }) };
    process.stdout.write(JSON.stringify({ hosts: { ...(login && { 'github.com': [one] }), ...state.hosts } }));
  }
  else if (args[0] !== 'api') fail(1, `unknown command "${args[0]}" for "gh"`);
  else if (state.signedOut) fail(4, 'To get started with GitHub CLI, please run:  gh auth login\nAlternatively, populate the GH_TOKEN environment variable with a GitHub API authentication token.');
  else if (state.expired) reply(401, { message: 'Bad credentials', status: '401' });
  else if (state.broken) reply(state.broken, { message: `HTTP ${state.broken}` });
  else if (state.limited) reply(200, { data: null, errors: [{ type: 'RATE_LIMITED', message: 'API rate limit exceeded' }] }, { 'X-Ratelimit-Remaining': 0, 'X-Ratelimit-Reset': state.limited });
  else {
    const said = answer(state, { args, ...body });
    setGitHub(folder, state);
    if (said.error) errors(...said.error);
    else if (said.escape && !args.includes('--allow-escape-sequences')) fail(1, 'the response contains terminal escape sequences; pass --allow-escape-sequences to output it anyway');
    else reply(said.status ?? 200, state.partly ? { ...said.content, errors: [{ type: 'FORBIDDEN', message: 'Resource protected by organization SAML enforcement.' }] } : said.content);
  }
}
