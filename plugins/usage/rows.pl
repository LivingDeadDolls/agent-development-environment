#!/usr/bin/perl
# 使用量を、サイドバーの行にして出す。会話はしない
use strict;
use warnings;
use utf8;
use FindBin '$Bin';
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
