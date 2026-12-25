import assert from 'node:assert/strict';
import { test } from 'node:test';
import { guard, isPlain } from './secret.ts';

// 本物の鍵を探す道具に見つからないように、つないで作る
const fake = (head: string, length: number) => head + 'Ab3x'.repeat(20).slice(0, length);
const key = fake('sk-', 40);

test('貼り付けた鍵は、名前に置き換わる', () => {
  assert.deepEqual(guard(key, 1), { text: 'SECRET_1', found: [{ name: 'SECRET_1', value: key }] });
  const env = `# 設定\nOPENAI_API_KEY="${key}"\nPORT=3000\nOTHER=${key}\n`;
  assert.deepEqual(guard(env, 1), { text: '# 設定\nOPENAI_API_KEY="«OPENAI_API_KEY»"\nPORT=3000\nOTHER=OPENAI_API_KEY\n', found: [{ name: 'OPENAI_API_KEY', value: key }] });
  const [github, pem] = [fake('ghp_', 36), '-----BEGIN RSA PRIVATE KEY-----\nabc\n-----END RSA PRIVATE KEY-----'];
  assert.deepEqual(guard(`${github} と ${pem}`, 3).found, [
    { name: 'SECRET_3', value: github },
    { name: 'SECRET_4', value: pem },
  ]);
  const aws = `aws_secret_access_key = ${fake('', 40)}`;
  assert.deepEqual(guard(aws, 1).text, 'aws_secret_access_key = «aws_secret_access_key»');
});

test('鍵でないものは、そのまま', () => {
  for (const text of ['', 'sk-short', 'task-0123456789012345678901234', '3f2a9c0d1b4e5f60718293a4b5c6d7e8f9012345', 'const token: string = value;', 'https://example.com/ghp_abc', 'desk-lamp-with-a-very-long-name-indeed']) {
    assert.deepEqual(guard(text, 1), { text, found: [] });
  }
});

test('短い値と、英小文字だけの言葉は、伏せられないと分かる', () => {
  for (const value of ['abc12', 'postgres', ' password\n']) assert.ok(isPlain(value), value);
  for (const value of ['', 'hunter2', 'correcthorsebattery', 'Passw0rd']) assert.ok(!isPlain(value), value);
});
