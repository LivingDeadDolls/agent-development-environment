#!/usr/bin/perl
# 使うアカウントを替える。引数は、claude か codex と、設定ディレクトリ（空なら、指定しない）
use strict;
use warnings;
use utf8;
use FindBin '$Bin';
chdir $Bin;
require './common.pl';

switch_to(@ARGV);
