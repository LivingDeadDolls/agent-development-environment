#!/usr/bin/perl
# 頼まれた文（コミットメッセージなど）を書く。引数は書き方、標準入力は材料（plugins/README.md の「短い文を書く」）
use strict;
use warnings;
use utf8;
use FindBin;
require "$FindBin::Bin/api.pl";

my $material = do { local $/; <STDIN> };
print write_text($ARGV[0], decode_utf8($material // '')), "\n";
