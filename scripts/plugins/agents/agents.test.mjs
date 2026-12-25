// エージェントの表（plugins/agents/plugin.toml）と、起動のスクリプト。本物は動かさず、引数を出すだけの偽物に渡して確かめる
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const plugin = join(dirname(fileURLToPath(import.meta.url)), '../../../plugins/agents');
/** 表の 1 行ずつ: { id, name, program, with } */
const agents = readFileSync(join(plugin, 'plugin.toml'), 'utf8')
  .split('[[agents]]\n')
  .slice(1)
  .map((text) => ({
    id: /^id = "(.+)"/m.exec(text)[1],
    program: /^programs = \["(.+?)"/m.exec(text)[1],
    with: Object.fromEntries([...(/^with = \{(.*)\}/m.exec(text)?.[1] ?? '').matchAll(/(\w+) = "(.*?)"/g)].map(([, key, value]) => [key, value])),
  }));

const room = mkdtempSync(join(tmpdir(), 'agents-'));
after(() => rmSync(room, { recursive: true }));
const bin = join(room, 'bin');
const typed = join(room, 'typed');
mkdirSync(bin);
const script = (name, body) => writeFileSync(join(bin, name), `#!/bin/sh\n${body}\n`, { mode: 0o755 });
// アプリの CLI のふり。打ち込まれたものを残す
script('cli', `case "$1 $2" in 'tab open') echo 1.2 ;; 'tab send') printf %s "$4" > '${typed}' ;; quote*) shift; printf "'%s'" "$(printf %s "$1" | sed "s/'/'\\\\\\\\''/g")" ;; esac`);
for (const { program } of agents) script(program, `IFS='|'; echo "$*"; [ -t 0 ] || cat`);

/** id のエージェントを始めたときに、そのコマンドに渡る引数と、標準入力。始められなければ、その理由 */
function start(id, prompt, args = '') {
  const { program, with: own } = agents.find((one) => one.id === id);
  const given = Object.fromEntries(Object.entries({ ...own, program }).map(([key, value]) => [`TASK_AGENT_${key.toUpperCase()}`, value]));
  const env = { PATH: `${bin}:/usr/bin:/bin`, TASK_CLI: join(bin, 'cli'), TASK_LANGUAGE: 'ja', TASK_PLUGIN_DATA: room, PLUGIN_ARGS: args, ...given };
  const { status, stdout, stderr } = spawnSync(join(plugin, 'start.sh'), prompt === undefined ? [] : [prompt], { env, encoding: 'utf8' });
  if (status) return stderr.trim();
  assert.equal(stdout, '1.2\n');
  const line = readFileSync(typed, 'utf8');
  assert.ok(line.startsWith('\u0015') && !/ {2}|\s$/.test(line.split("'")[0].trimEnd()), JSON.stringify(line));
  return spawnSync('/bin/zsh', ['-fc', line.slice(1)], { env, encoding: 'utf8' }).stdout.trimEnd();
}

test('表のとおりの引数で始まり、指示は 1 つの引数として届く', () => {
  const words = "it's \"$HOME\"\n直して";
  for (const [id, plain, asked] of [
    ['gemini', '', '--prompt-interactive|'],
    ['copilot', '', '--interactive|'],
    ['opencode', '', '--prompt|'],
    ['cursor', '', '--|'],
    ['auggie', '', ''],
    ['cline', '', '--tui|'],
    ['goose', 'session', 'run|--interactive|--text|'],
    ['kiro', 'chat', 'chat|--|'],
    ['hermes', '', 'chat|--query|'],
    ['openclaw', 'tui', 'tui|--message|'],
    ['amp', '', '\n'],
  ]) {
    assert.equal(start(id), plain, id);
    assert.equal(start(id, words), asked + words, id);
  }
  assert.equal(start('goose', words, "--model 'a b'"), `run|--interactive|--model|a b|--text|${words}`);
  assert.equal(start('goose', undefined, '--debug'), 'session|--debug');
  assert.equal(start('rovo'), 'rovodev|run');
});

test('オプションやサブコマンドと読み違える指示は、前に空白を付ける', () => {
  for (const [prompt, given] of [['resume', ' resume'], ['- a\n- b', ' - a\n- b'], ['/init', '/init'], ['直して', '直して'], ['fix it', 'fix it']]) assert.equal(start('droid', prompt), `--|${given}`);
});

test('指示を渡せないものは、指示を付けると、理由を出して始めない', () => {
  assert.match(start('kimi', 'a b'), /^kimi には、初めの指示を渡せません/);
  assert.equal(start('kimi'), '');
});

test('アイコンは、表にあるエージェントのもので、外のものを読まない', () => {
  const icons = readdirSync(join(plugin, 'icons')).filter((name) => name !== 'LICENSE');
  for (const name of icons) {
    assert.ok(agents.some(({ id }) => name === `${id}.svg`), name);
    assert.doesNotMatch(readFileSync(join(plugin, 'icons', name), 'utf8').replace('http://www.w3.org/2000/svg', ''), /<script|https?:|currentColor|<image/i, name);
  }
  assert.ok(icons.length > 20 && existsSync(join(plugin, 'icons/LICENSE')));
});
