#!/usr/bin/perl
# 貼り付けた画像を、送るまで手元に置く。GitHub に送るのは write.pl（文の中の attached:<名前> を、送った先の URL に替える）。
# 引数は、名前・種類・何番目の続きか・中身（base64）。コマンドの引数には長さの上限があるので、分けて受け取る
use strict;
use warnings;
use utf8;
use FindBin '$Bin';
use MIME::Base64 'decode_base64';
require "$Bin/common.pl";
our $DATA;

# GitHub が受け付ける画像の上限
my $MOST = 10 * 1024 * 1024;
my %KINDS = ('image/png' => 'png', 'image/jpeg' => 'jpg', 'image/gif' => 'gif', 'image/webp' => 'webp');

run_main(sub {
  my ($name, $type, $at, $bytes) = @ARGV;
  my $kind = $KINDS{ $type // '' };
  die "unknown: $type\n" unless $kind && ($name // '') =~ /^[\w-]{8,64}$/ && ($at // '') =~ /^\d+$/;
  mkdir "$DATA/attach";
  # 送らなかったもの
  unlink grep { !fresh($_, 30 * 86400) } glob "\Q$DATA\E/attach/*" if $at == 0;
  my $place = "$DATA/attach/$name.$kind";
  my $more = decode_base64($bytes // '');
  if (($at ? -s $place // 0 : 0) + length $more > $MOST) {
    unlink $place;
    die t('image-too-big') . "\n";
  }
  open my $out, $at ? '>>:raw' : '>:raw', $place or die "$place: $!\n";
  print $out $more;
  close $out or die "$place: $!\n";
});
