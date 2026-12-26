#!/usr/bin/perl
# claude のステータスラインとして呼ばれ（プラグインの open.sh が --settings で渡す）、標準入力の JSON をアプリに渡して、見出しに出させる。
# 利用者のステータスラインがあれば、同じ JSON を渡して動かし、出力をそのまま出す。無ければ、何も出さない。
# settings <プロジェクト> <設定ディレクトリ> で呼ぶと、--settings に渡す JSON を出す。利用者の設定ファイルは、読むだけで書き換えない
use strict;
use warnings;
use Cwd qw(abs_path);
use JSON::PP;
use POSIX qw(setsid);

# 利用者のステータスライン。claude と同じ順で、後のものを優先する
sub theirs {
  my ($project, $config) = @_;
  my %line;
  for my $file ("$config/settings.json", "$project/.claude/settings.json", "$project/.claude/settings.local.json") {
    open my $fh, '<', $file or next;
    my $settings = eval { JSON::PP->new->utf8->relaxed->decode(join '', <$fh>) };
    next unless ref $settings eq 'HASH' && ref $settings->{statusLine} eq 'HASH';
    %line = (%line, %{ $settings->{statusLine} });
  }
  return \%line;
}

my $usual = "$ENV{HOME}/.claude";
if (@ARGV && $ARGV[0] eq 'settings') {
  my (undef, $project, $config) = @ARGV;
  (my $me = abs_path($0)) =~ s/'/'\\''/g;
  utf8::decode($me);
  # 余白や更新の間隔は、利用者のもののまま
  my %line = (%{ theirs($project, $config || $usual) }, type => 'command', command => "'$me'");
  print JSON::PP->new->utf8->canonical->encode({ statusLine => \%line }), "\n";
  exit;
}

my $said = do { local $/; <STDIN> } // '';

# tmux などの中では、タブの前面にいるのは別のもの。出力はステータスラインになるので、切り離して渡す
if (length($ENV{TASK_TAB} // '') && !grep { length($ENV{$_} // '') } qw(TMUX STY ZELLIJ)) {
  my $child = fork;
  if (defined $child && !$child) {
    setsid;
    open STDIN, '<', '/dev/null';
    open STDOUT, '>', '/dev/null';
    open STDERR, '>', '/dev/null';
    exec $ENV{TASK_CLI}, 'claude', 'status', $said or POSIX::_exit(1);
  }
}

my $now = eval { JSON::PP->new->utf8->decode($said) } // {};
my $project = $now->{workspace}{project_dir} // '.';
utf8::encode($project);
my $command = theirs($project, $ENV{CLAUDE_CONFIG_DIR} || $usual)->{command} // '';
exit unless length $command;
utf8::encode($command);
# 入れ替わって動かす。claude が途中で止めても、残らない
open my $copy, '+>', undef or exit 1;
print $copy $said;
seek $copy, 0, 0;
open STDIN, '<&', $copy or exit 1;
exec '/bin/sh', '-c', $command;
