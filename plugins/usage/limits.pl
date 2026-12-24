#!/usr/bin/perl
# 登録してある全部のアカウントの使用量を、JSON で出す。余裕の少ない順。引数に now を付けると、保存したものを使わずに聞き直す
use strict;
use warnings;
use utf8;
use FindBin '$Bin';
use JSON::PP;
use List::Util 'max';
chdir $Bin;
require './common.pl';
our %NAMES;

my @accounts;
for my $service (services()) {
  my $used = setting($service, 'config_dir');
  my @folders = map { $$_[1] } registered($service);
  # 登録していないものを使っていれば、それも
  unshift @folders, $used unless grep { $_ eq $used } @folders;
  push @accounts, map { { service => $service, folder => $_, active => $_ eq $used ? JSON::PP::true : JSON::PP::false } } @folders;
}
refresh(($ARGV[0] // '') eq 'now' ? 0 : 4, map { [@$_{qw(service folder)}] } @accounts);
for (@accounts) {
  my $usage = usage_of(@$_{qw(service folder)});
  $$_{name} = $NAMES{ $$_{service} };
  $$_{account} = name_of(@$_{qw(service folder)});
  $$_{rows} = [map { row_of($_) } @{ $$usage{windows} }];
  $$_{note} = t($$usage{reason} // 'none') . t('gap') . t(($$usage{reason} // 'none') . 'Detail', command => $$_{service}) unless @{ $$_{rows} };
  $$_{at} = clock($$usage{at}) if $$usage{at};
  $$_{most} = max(-1, map { $$_{percent} } @{ $$usage{windows} });
}
# 桁を数として渡す（文字だと、ページで比べられない）
print JSON::PP->new->canonical->encode([sort { $$b{most} <=> $$a{most} } @accounts]);
