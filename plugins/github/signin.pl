#!/usr/bin/perl
# 新しいタブで、gh にサインインしてもらう。引数は、login か refresh（権限を足す）と、ホスト。
# サインインは gh と利用者の間だけで行い、こちらはトークンに触れない
use strict;
use warnings;
use utf8;
use FindBin '$Bin';
require "$Bin/common.pl";

run_main(sub {
  my ($how, $host) = @ARGV;
  my @words = (gh_path(), 'auth', ($how // '') eq 'refresh' ? ('refresh', '--scopes', 'project,read:org') : 'login', '--hostname', ($host // '') =~ /^[\w.-]+$/ ? $host : 'github.com');
  my $folder = env('PLUGIN_CONFIG_DIR');
  my $command = ($folder eq '' ? '' : 'GH_CONFIG_DIR=' . app('quote', expand($folder)) . ' ') . app('quote', @words);
  my $tab = app('tab', 'open');
  app('tab', 'focus', $tab);
  app('tab', 'send', $tab, '--enter', '--', $command);
});
