#!/usr/bin/perl
# 使ったトークンと、おおよその費用を、JSON で出す。引数は、いつまで遡るか（24h・7d・30d・90d）。
# 記録を読んでよいと言われる（引数 allow。設定の「トークンと費用を集計」と同じ）までは、何も読まない
use strict;
use warnings;
use utf8;
use FindBin '$Bin';
use JSON::PP;
use Time::Local 'timelocal';
chdir $Bin;
require './common.pl';
require './count.pl';

my $span = $ARGV[0] // '7d';
if ($span eq 'allow') {
  app('config', 'set', 'plugins.usage.tokens', 'true');
  exit;
}
my $json = JSON::PP->new->canonical;
if (($ENV{PLUGIN_TOKENS} // '') ne 'true') {
  print $json->encode({ allowed => JSON::PP::false });
  exit;
}
my %SPANS = ('24h' => 1, '7d' => 7, '30d' => 30, '90d' => 90);
my $days = $SPANS{$span} // die "24h, 7d, 30d, 90d\n";
my $counting = count();

# 24 時間は 1 時間ごと、ほかは、この場所の日付ごと
my $hourly = $days == 1;
my (@buckets, %bucket);
if ($hourly) {
  my $now = int(time / 3600);
  @buckets = map { $bucket{$_} = $_ - $now + 23; (localtime $_ * 3600)[2] . ':00' } $now - 23 .. $now;
} else {
  my @today = localtime;
  for my $back (reverse 0 .. $days - 1) {
    # 昼の 12 時から数える（夏時間の切り替わりで、日がずれないように）
    my ($day, $month, $year) = (localtime timelocal(0, 0, 12, @today[3, 4, 5]) - $back * 86_400)[3, 4, 5];
    $bucket{"$year/$month/$day"} = @buckets;
    push @buckets, $month + 1 . "/$day";
  }
}
my %named;
sub place { return $hourly ? $bucket{ $_[0] } : $bucket{ $named{ $_[0] } //= join '/', (localtime $_[0] * 3600)[5, 4, 3] } }

my $db = database();
my $files = $db->selectall_hashref('select id, service, account, project, talk, started from files', 'id');
my %wanted = map { $_ => 1 } services();
my $rows = $db->selectall_arrayref(
  'select u.at, u.file, m.name, u.long, u.factor, sum(u.input), sum(u.output), sum(u.read), sum(u.written), sum(u.written_long), count(*)
  from used u join models m on m.id = u.model where u.at >= ? group by u.at, u.file, u.model, u.long, u.factor', undef, int(time / 3600) - $days * 24);
my (%cells, %talks, %unpriced);
for (@$rows) {
  my ($at, $file, $model, $long, $factor, @tokens) = @$_;
  my $replies = pop @tokens;
  my $from = $$files{$file};
  my $place = place($at);
  next unless defined $place && $wanted{ $$from{service} };
  my $cost = price($model, $long, $factor, @tokens);
  my ($input, $output, $read, $written, $written_long) = @tokens;
  my @used = ($input, $output, $read, $written + $written_long, $cost // 0, $replies);
  my $name = plain($model);
  my $cell = $cells{ join "\n", $place, $$from{service}, $$from{account}, $name, $$from{project} // '' } //= [(0) x 6];
  my $talk = $talks{ join "\n", $$from{service}, $$from{talk} // $file } //= [(0) x 6];
  # 会話の代表は、一番早く始めた記録
  $$talk[6] = $from if !$$talk[6] || $$from{started} < $$talk[6]{started};
  for my $sum ($cell, $talk) { $$sum[$_] += $used[$_] for 0 .. 5 }
  $unpriced{$name} += $input + $output + $read + $written + $written_long unless defined $cost;
}
my $total = sub { my ($one) = @_; return $$one[0] + $$one[1] + $$one[2] + $$one[3] };
my @long = sort { $talks{$b}[4] <=> $talks{$a}[4] || $total->($talks{$b}) <=> $total->($talks{$a}) } keys %talks;
print $json->encode({
  allowed => JSON::PP::true,
  counting => $counting,
  checked => prices_checked(),
  buckets => \@buckets,
  # [区切り, サービス, アカウント, モデル, プロジェクト, 入力, 出力, キャッシュの読み, キャッシュの書き, 費用, 返事の数]
  cells => [map { my ($place, $service, $account, $model, $project) = split /\n/, $_, 5; [$place + 0, $service, name_of($service, $account), $model, $project, map { $_ + 0 } @{ $cells{$_} }] } sort keys %cells],
  # 会話ごと。[始めた時刻, サービス, アカウント, プロジェクト, 入力, …（上と同じ）]
  talks => [map { my $from = $talks{$_}[6]; [clock($$from{started} * 3600), $$from{service}, name_of($$from{service}, $$from{account}), $$from{project} // '', map { $_ + 0 } @{ $talks{$_} }[0 .. 5]] } @long > 20 ? @long[0 .. 19] : @long],
  talkCount => scalar @long,
  unpriced => \%unpriced,
});
