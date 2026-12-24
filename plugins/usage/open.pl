#!/usr/bin/perl
# 使用量のページを前に出す。このタスクに開いてあれば、それを使う
use strict;
use warnings;
use utf8;
use FindBin '$Bin';
use JSON::PP 'decode_json';
chdir $Bin;
require './common.pl';

my $task = $ENV{TASK_ID} // do {
  print STDERR t('noTask'), "\n";
  exit 1;
};
my $kind = 'usage.main';
my ($tab) = map { $$_{tab} } grep { $$_{kind} eq $kind } @{ JSON::PP->new->decode(join '', app('tab', 'list', '--task', $task, '--json')) };
($tab) = app('tab', 'open', '--task', $task, '--kind', $kind) unless $tab;
app('tab', 'focus', $tab);
