#!/usr/bin/perl
# 使用量を、サイドバーの行にして出す。会話はしない
use strict;
use warnings;
use utf8;
use Cwd 'getcwd';
use FindBin '$Bin';
# 開いているタスクのフォルダで動かされる
my $here = getcwd();
chdir $Bin;
require './common.pl';
our %NAMES;

refresh(4, map { [$_, setting($_, 'config_dir')] } services());
for my $service (services()) {
  my $folder = setting($service, 'config_dir');
  # 押したときにすること。アカウントを分けていれば、選ばせる
  my @accounts = registered($service);
  unshift @accounts, [t('unset'), ''] if @accounts;
  my @items = map { join "\t", '', $$_[0], $$_[1] eq $folder ? 'selected' : '', 'use', $service, $$_[1] } @accounts;
  push @items, join "\t", '', t('open'), '', 'open';
  my $usage = usage_of($service, $folder);
  my @rows = map { row_of($_) } @{ $$usage{windows} };
  my $none = $$usage{reason} // 'none';
  @rows = { title => '', value => t($none), detail => t("${none}Detail", command => $service) } unless @rows;
  my $name = name_of($service, $folder);
  for (@rows) {
    $$_{title} = join ' ', $NAMES{$service}, $$_{title} || ();
    $$_{detail} = "$name: $$_{detail}" if $name ne '';
    print join("\t", map { $_ // '' } @$_{qw(title value ratio detail tone mark)}), "\n", map { "$_\n" } @items;
  }
}

if (defined $ENV{TASK_ID} && ($ENV{PLUGIN_CONTEXT} // '') eq 'true') {
  require './context.pl';
  # 分からなくても、上限の行は出す
  my $context = eval { context_in($here) };
  if ($context) {
    my ($service, $tokens, $window) = @$context{qw(service tokens window)};
    my $part = $window ? $tokens / $window * 100 : undef;
    print join("\t", t('context', name => $NAMES{$service}), join(' ・ ', defined $part ? sprintf('%.0f%%', $part) : (), compact($tokens)), $part // '', t('contextDetail'), ($part // 0) >= 80 ? 'warning' : ''), "\n";
  }
}

if (($ENV{PLUGIN_TOKENS} // '') eq 'true') {
  require './count.pl';
  # 数えられなくても、上限の行は出す
  my $today = eval { today() };
  print join("\t", t('today'), sprintf('$%.2f', $$today{cost}) . ' ・ ' . compact($$today{tokens}), '', t('todayDetail')), "\n\t", t('open'), "\t\topen\n" if $today;
}

# 1234567 を、123.5万 や 1.2M に
sub compact {
  my ($count) = @_;
  for (split / /, t('compact')) {
    my ($unit, $size) = split /:/;
    return sprintf('%.1f', $count / $size) =~ s{\.0$}{}r . $unit if $count >= $size;
  }
  return $count;
}
