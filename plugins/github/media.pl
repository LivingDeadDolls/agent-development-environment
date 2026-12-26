#!/usr/bin/perl
# 本文の画像と動画を読み、data: の URL を JSON の配列で出す（読めなければ null）。引数は URL。
# GitHub が配るもの（*.githubusercontent.com）だけ。本文に書かれた外の画像も、GitHub が代わりに読んだもの（camo）の URL になっているので、
# 本文を開いたことが、画像を置いた人に伝わらない
use strict;
use warnings;
use utf8;
use FindBin '$Bin';
use MIME::Base64 'encode_base64';
require "$Bin/common.pl";
our $JSON;

my $MOST = 25_000_000;

run_main(sub {
  my @asking = map {
    my $url = $_;
    my $pid = 0;
    my $out;
    if ($url =~ m{^https://(?:[\w-]+\.)+githubusercontent\.com/}) {
      # いくつも同時に読む
      $pid = open($out, '-|') // die "fork: $!\n";
      if (!$pid) {
        binmode STDOUT;
        my ($code, $said, $type) = run(['curl', '--silent', '--fail', '--globoff', '--proto', '=https', '--max-time', '40', '--max-filesize', $MOST, '--write-out', '%{stderr}%{content_type}', $url], limit => 45);
        print "$type\n$said" if !$code && $type =~ m{^(?:image/(?:png|jpeg|gif|webp|avif|svg\+xml)|video/(?:mp4|webm|quicktime))\b} && length $said <= $MOST;
        exit;
      }
      binmode $out;
    }
    $out;
  } @ARGV;
  my @found = map {
    my $out = $_;
    local $/;
    my $said = $out ? <$out> : '';
    my ($type, $bytes) = ($said // '') =~ /\A([\w\/+.-]+)[^\n]*\n(.+)\z/s;
    defined $bytes ? "data:$type;base64," . encode_base64($bytes, '') : undef;
  } @asking;
  print $JSON->encode(\@found);
});
