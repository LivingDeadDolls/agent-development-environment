#!/usr/bin/perl
# エージェントに文を送る。GitHub には何も書かない。引数は、JSON で { text } と、次のどれか
#   { tab }                 動いているエージェントか会話のタブに
#   { task, agent }         そのタスクで、新しく始めて。agent は、プラグインの名前
#   { task, agent, chat }   そのタスクで、新しい会話を始めて
use strict;
use warnings;
use utf8;
use Encode 'encode_utf8';
use FindBin '$Bin';
require "$Bin/common.pl";
our $JSON;

run_main(sub {
  my $ask = $JSON->decode(encode_utf8($ARGV[0] // '{}'));
  my ($tab, $task, $agent, $text) = @$ask{qw(tab task agent text)};
  return app('tab', 'prompt', $tab, '--', $text) if defined $tab;
  if ($$ask{chat}) {
    my $chat = app('chat', 'open', '--task', $task, '--agent', $agent, '--text', $text);
    my ($made) = grep { $$_{chat} == $chat } @{ app_json('chat', 'list', '--task', $task) };
    app('tab', 'focus', $$made{tab}) if $made && defined $$made{tab};
    return;
  }
  my ($plugin) = grep { $$_{id} eq $agent && $$_{enabled} } @{ app_json('plugin', 'list') };
  my ($command) = grep { $$_{prompt} } @{ $plugin ? $$plugin{commands} // [] : [] };
  problem('gone') unless $command;
  # 「-」で始まると、エージェントの本体が、自分への指定として読む（標準の「タスクを作る」と同じ）
  $text =~ s/^(?=-)/ /;
  # どのタスクで始めるかは、環境変数で決まる
  local $ENV{TASK_ID} = $task;
  delete local $ENV{TASK_TAB};
  app($agent, $$command{id}, $text);
});
