// GitHub のプラグインのスクリプトを、アプリの代わりに動かす道具。gh も、アプリの CLI も、送り先のリポジトリも偽物で、外には何も届かない。
import { execFile, execFileSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gitHub, prepareGh, setGitHub } from './gh.mjs';
import { REPO } from './github.mjs';

export const plugin = fileURLToPath(new URL('../../../plugins/github', import.meta.url));

/** PR の試験に使うリポジトリ。取ってくる先も送る先も、隣のフォルダで、外には出ない。fix/login には、main に無いコミットが 2 つある */
export function repository(folder) {
  const bare = `${folder}.git`;
  const git = (...words) => execFileSync('git', ['-C', folder, '-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false', ...words], { encoding: 'utf8', stdio: 'pipe', env: { PATH: process.env.PATH, HOME: folder } }).trim();
  mkdirSync(folder, { recursive: true });
  execFileSync('git', ['init', '-q', '--bare', bare], { stdio: 'pipe' });
  git('init', '-q', '-b', 'main');
  git('remote', 'add', 'origin', `git@github.com:${REPO}.git`);
  // ssh の代わり。どのリポジトリを頼まれても、隣のフォルダで答える
  const ssh = join(bare, 'ssh');
  writeFileSync(ssh, `#!/bin/sh\nfor last; do :; done\ncase $last in\n  git-upload-pack*) exec git upload-pack '${bare}' ;;\n  git-receive-pack*) exec git receive-pack '${bare}' ;;\nesac\nexit 1\n`, { mode: 0o755 });
  git('config', 'core.sshCommand', ssh);
  const commit = (title, body = '') => {
    writeFileSync(join(folder, 'a.txt'), `${title}\n`);
    git('add', '.');
    git('commit', '-q', '-m', title, ...(body ? ['-m', body] : []));
  };
  commit('はじめ');
  git('push', '-q', '-u', 'origin', 'main');
  git('update-ref', 'refs/remotes/origin/main', 'HEAD');
  git('symbolic-ref', 'refs/remotes/origin/HEAD', 'refs/remotes/origin/main');
  git('switch', '-q', '-c', 'fix/login');
  commit('戻り先を覚える', '前のページの URL を、クエリで渡す。');
  commit('試験を足す');
  return { folder, bare, git, commit };
}

/** 偽のアプリの CLI。頼まれたことを 1 行ずつ記録し、決めた返事をする。返事が { refused: 理由 } なら断る */
function prepareApp(folder, answers) {
  const [program, log, script] = ['app', 'app.txt', 'app.cjs'].map((name) => join(folder, name));
  writeFileSync(log, '');
  writeFileSync(join(folder, 'answers.json'), JSON.stringify(answers));
  writeFileSync(
    script,
    `const words = process.argv.slice(2);
const answers = JSON.parse(require('node:fs').readFileSync(${JSON.stringify(join(folder, 'answers.json'))}, 'utf8'));
// 材料は、標準入力で届く
if (words[0] === 'text') words.push(require('node:fs').readFileSync(0, 'utf8'));
require('node:fs').appendFileSync(${JSON.stringify(log)}, JSON.stringify(words) + '\\n');
const said = words[0] === 'quote' ? words.slice(1).map((word) => "'" + word + "'").join(' ') : answers[words.slice(0, 2).join(' ')];
if (said?.refused) {
  console.error(said.refused);
  process.exit(1);
}
if (said !== undefined) console.log(typeof said === 'string' ? said : JSON.stringify(said));
`,
  );
  writeFileSync(program, `#!/bin/sh\nexec '${process.execPath}' '${script}' "$@"\n`);
  chmodSync(program, 0o755);
  return program;
}

/** 試験のための、ひとそろい。dispose で消す */
export function world({ folder = mkdtempSync(join(tmpdir(), 'github-')), answers = {}, settings = {}, language = 'ja' } = {}) {
  const at = (name) => join(folder, name);
  mkdirSync(at('data'), { recursive: true });
  const gh = prepareGh(at('gh'));
  const work = repository(at('web-app'));
  const cli = prepareApp(folder, { 'project list': [{ id: 1, name: 'web-app', path: work.folder }], 'task list': [{ id: 1, project: 1, title: 'login', folder: null, place: '' }], 'task add': '5', 'plugin list': [{ id: 'claude', name: 'Claude Code', enabled: true, commands: [{ id: 'start', prompt: true }] }], 'tab list': [], 'chat list': [], 'tab open': '1.9', ...answers });
  // ログインシェルの代わり。本物だと、PATH を足して、本物の gh を見つけてしまう
  const shell = at('shell');
  writeFileSync(shell, '#!/bin/sh\nexec /bin/sh -c "$2"\n', { mode: 0o755 });
  const env = { PATH: '/usr/bin:/bin:/usr/sbin:/sbin', HOME: folder, SHELL: shell, TASK_PLUGIN_DATA: at('data'), TASK_CLI: cli, TASK_ID: '1', TASK_LANGUAGE: language, PLUGIN_COMMAND: gh, PLUGIN_CONFIG_DIR: '', PLUGIN_DRAFT: 'false', ...settings };
  /** プラグインのスクリプトを動かす。{ code, out, error } */
  const run = (script, words = [], { cwd = work.folder, more = {} } = {}) =>
    new Promise((done) => {
      execFile(join(plugin, script), words.map(String), { cwd, env: { ...env, ...more }, encoding: 'utf8', maxBuffer: 1 << 26 }, (e, out, error) => done({ code: e ? e.code : 0, out, error: error.trimEnd() }));
    });
  return {
    folder,
    work,
    gh: at('gh'),
    env,
    run,
    /** load.pl の返事 */
    load: async (most, name, ...words) => JSON.parse((await run('load.pl', [most, name, ...words])).out),
    /** write.pl に頼む */
    write: (act) => run('write.pl', [JSON.stringify(act)]),
    /** GitHub の側にあるものを変える */
    change: (act) => {
      const state = gitHub(at('gh'));
      act(state);
      setGitHub(at('gh'), state);
    },
    /** アプリの CLI の返事を変える */
    answer: (more) => writeFileSync(at('answers.json'), JSON.stringify({ ...JSON.parse(readFileSync(at('answers.json'), 'utf8')), ...more })),
    /** アプリの CLI に頼まれたこと */
    told: () => (existsSync(at('app.txt')) ? readFileSync(at('app.txt'), 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line)) : []),
    dispose: () => rmSync(folder, { recursive: true, force: true }),
  };
}
