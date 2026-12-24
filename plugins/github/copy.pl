#!/usr/bin/perl
# 引数の文字を、クリップボードに入れる。ページからは、クリップボードに触れない
use strict;
use warnings;
use utf8;
use Encode 'encode_utf8';
use FindBin '$Bin';
require "$Bin/common.pl";

run_main(sub {
  # 文字コードを決めておかないと、日本語が化ける
  my ($code, undef, $err) = run(['/usr/bin/pbcopy'], input => encode_utf8($ARGV[0] // ''), env => { LC_CTYPE => 'UTF-8' });
  die $err if $code;
});
