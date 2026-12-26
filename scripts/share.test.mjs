// Claude Code のアカウントの設定を、共有する・分ける（plugins/claude/share.sh と open.sh）。本物の設定とログインには触らない。mise run check:plugins
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, readlinkSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';

function setup(t) {
  const root = mkdtempSync(join(tmpdir(), 'share-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const [home, account, data] = ['home', 'acc ount', 'data'].map((name) => join(root, name));
  const put = (path, text) => (mkdirSync(dirname(path), { recursive: true }), writeFileSync(path, text));
  mkdirSync(data);
  const cli = join(root, 'cli');
  // quote は、アプリの CLI と同じく、シェルに渡せる形にする
  put(cli, `#!/bin/sh\ncase $1 in quote) shift; for one; do printf "'%s' " "$one"; done ;; tab) [ "$2" != open ] || echo 1.2; [ "$2" != send ] || printf '%s\\n' "$4" > "${root}/sent" ;; esac\n`);
  execFileSync('chmod', ['+x', cli]);
  const run = (script, mode, ...args) =>
    execFileSync(`plugins/claude/${script}`, args, { encoding: 'utf8', env: { HOME: home, PATH: '/usr/bin:/bin', TASK_CLI: cli, TASK_LANGUAGE: 'ja', TASK_PLUGIN_DATA: data, PLUGIN_ACCOUNT_SETTINGS: mode, PLUGIN_SESSION_INFO: 'false', PLUGIN_COMMAND: '', PLUGIN_ARGS: '', PLUGIN_MODEL: '', PLUGIN_PERMISSION_MODE: '', PLUGIN_EFFORT: '', PLUGIN_ACCOUNTS: '', PLUGIN_CONFIG_DIR: account } });
  const read = (...path) => readFileSync(join(account, ...path), 'utf8');
  return { home, account, put, run, read, share: (mode) => run('share.sh', mode, account), sent: () => readFileSync(join(root, 'sent'), 'utf8') };
}
const isLink = (path) => lstatSync(path, { throwIfNoEntry: false })?.isSymbolicLink() ?? false;

test('共有すると ~/.claude のものになり、分けると、元のものがそのまま戻る', (t) => {
  const { home, account, put, read, share } = setup(t);
  for (const [name, text] of [['CLAUDE.md', 'usual'], ['rules/a.md', 'rule'], ['settings.json', '{}'], ['skills/both/SKILL.md', 'usual'], ['skills/synced/x/SKILL.md', 'other account']]) put(join(home, '.claude', name), text);
  const mine = { 'CLAUDE.md': 'mine', 'settings.json': '{"mine":1}', 'keybindings.json': 'keys', 'skills/both/SKILL.md': 'mine', 'skills/only/SKILL.md': 'mine', 'skills/synced/y/SKILL.md': 'synced', '.claude.json': 'login', '.credentials.json': 'secret', 'projects/p/1.jsonl': 'talk' };
  for (const [name, text] of Object.entries(mine)) put(join(account, name), text);

  for (let i = 0; i < 2; i++) share('shared');
  assert.deepEqual(['CLAUDE.md', 'rules/a.md', 'settings.json', 'skills/both/SKILL.md'].map((name) => read(name)), ['usual', 'rule', '{}', 'usual']);
  assert.ok(!existsSync(join(account, 'keybindings.json')) && !existsSync(join(account, 'skills/only')), '~/.claude に無いものは、効かない');
  assert.deepEqual(['.claude.json', '.credentials.json', 'projects/p/1.jsonl', 'skills/synced/y/SKILL.md'].map((name) => [read(name), isLink(join(account, name))]), ['login', 'secret', 'talk', 'synced'].map((text) => [text, false]), 'ログインと、アカウントから届いたものは、分けたまま');
  assert.deepEqual(readdirSync(join(account, 'skills')).sort(), ['both', 'synced']);
  // 後から足したものと、消したもの
  put(join(home, '.claude/skills/new/SKILL.md'), 'new');
  rmSync(join(home, '.claude/rules'), { recursive: true });
  share('shared');
  assert.deepEqual([read('skills/new/SKILL.md'), isLink(join(account, 'rules'))], ['new', false]);

  for (let i = 0; i < 2; i++) share('separate');
  for (const [name, text] of Object.entries(mine)) assert.equal(read(name), text, name);
  assert.deepEqual([isLink(join(account, 'CLAUDE.md')), existsSync(join(account, 'skills/new')), existsSync(join(account, '.own'))], [false, false, false]);
  assert.equal(readFileSync(join(home, '.claude/CLAUDE.md'), 'utf8'), 'usual', '普段のログインのものは、変わらない');
});

test('共有している間に置き換わったものも、利用者が自分で張ったリンクも、消さない', (t) => {
  const { home, account, put, read, share } = setup(t);
  put(join(home, '.claude/settings.json'), 'usual');
  put(join(home, 'dotfiles/CLAUDE.md'), 'dots');
  put(join(account, 'settings.json'), 'mine');
  execFileSync('ln', ['-s', join(home, 'dotfiles/CLAUDE.md'), join(account, 'CLAUDE.md')]);
  share('shared');
  rmSync(join(account, 'settings.json'));
  put(join(account, 'settings.json'), 'replaced');
  share('shared');
  assert.deepEqual([read('settings.json'), read('.own/settings.json'), read('.own/settings.json.1')], ['usual', 'mine', 'replaced']);
  share('separate');
  assert.deepEqual([read('settings.json'), read('.own/settings.json.1'), readlinkSync(join(account, 'CLAUDE.md'))], ['mine', 'replaced', join(home, 'dotfiles/CLAUDE.md')]);
});

test('起動するとき、共有なら、プラグインの置き場所と MCP サーバーも普段のものにする。普段のログインには、何も付けない', (t) => {
  const { home, account, put, run, sent } = setup(t);
  put(join(home, '.claude/CLAUDE.md'), 'usual');
  const command = (mode, ...args) => (run('open.sh', mode, ...args), sent().trim().replace(/^\x15/, '').replaceAll(/ +/g, ' '));
  const at = `CLAUDE_CONFIG_DIR='${account}'`;
  assert.equal(command('shared'), `${at} CLAUDE_CODE_PLUGIN_CACHE_DIR='${home}/.claude/plugins' claude`);
  put(join(home, '.claude.json'), '{"mcpServers":{}}');
  assert.equal(command('shared', '--', 'go'), `${at} CLAUDE_CODE_PLUGIN_CACHE_DIR='${home}/.claude/plugins' claude --mcp-config='${home}/.claude.json' '--' 'go'`);
  assert.ok(isLink(join(account, 'CLAUDE.md')));
  assert.equal(command('separate'), `${at} claude`);
  assert.ok(!existsSync(join(account, 'CLAUDE.md')));
});
