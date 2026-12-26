#!/usr/bin/perl
# リンクを、macOS の既定のブラウザーで開く。引数は URL。ほかのアプリを開くもの（file: や独自のもの）は断る
use strict;
use warnings;
use utf8;
use FindBin '$Bin';
require "$Bin/common.pl";

run_main(sub {
  my ($url) = @ARGV;
  die t('not-a-link') . "\n" unless ($url // '') =~ m{^https?://[^\s\x00-\x1f]+$}i;
  my ($code, undef, $err) = run(['/usr/bin/open', $url]);
  die $err if $code;
});
