#!/usr/bin/perl
# 使うアカウントを替える。引数は、claude か codex と、設定ディレクトリ（空なら、指定しない）。次に開く会話から変わる
use strict;
use warnings;
use utf8;
use FindBin '$Bin';
chdir $Bin;
require './common.pl';
our $project;

my ($service, $folder) = @ARGV;
my $key = "plugins.$service.config_dir";
my %everywhere = settings();
# このプロジェクトだけの値で動いているなら、それを替える
if (!defined $project || setting($service, 'config_dir') eq ($everywhere{$key} // '')) {
  app('config', 'set', $key, $folder);
  exit unless defined $project;
  my %here = settings('--project', $project);
  exit if $here{$key} eq $folder;
}
app('config', 'set', $key, $folder, '--project', $project);
