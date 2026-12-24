#!/usr/bin/perl
# 上限に近づいたときと、達したときに、1 回ずつ知らせる。達したら、余裕のあるアカウントを勧める（設定でオンなら、自動で替える）。
# エージェントの返事が終わるたびに動くが、使用量を聞くのは 4 分に 1 回まで
use strict;
use warnings;
use utf8;
use Fcntl ':flock';
use FindBin '$Bin';
use JSON::PP;
use List::Util 'max';
chdir $Bin;
require './common.pl';
our %NAMES;

my $notify = ($ENV{PLUGIN_NOTIFY} // '') ne 'false';
my $automatic = ($ENV{PLUGIN_AUTO_SWITCH} // '') eq 'true';
exit unless $notify || $automatic;
sub show { my ($title, @detail) = @_; app('notice', 'show', $title, @detail ? ('--detail', join t('gap'), @detail) : ()) if $notify }
# エラーは、上限に達したからかもしれない
my $minutes = ($ENV{TASK_EVENT} // '') eq 'tab-error' ? 1 : 4;
refresh($minutes, map { [$_, setting($_, 'config_dir')] } services());

# 知らせたもの（枠 → 段階）。同じ枠のことを、いくつものタブから知らせないように
my $place = "$ENV{TASK_PLUGIN_DATA}/told.json";
open my $lock, '>', "$place.lock" or die "$place.lock: $!\n";
flock $lock, LOCK_EX;
my $told = decode_json(slurp($place) // '{}');
# 戻った枠のことは忘れる
delete $$told{$_} for grep { /(\d+)\z/ && $1 * 600 < time } keys %$told;

for my $service (services()) {
  my $folder = setting($service, 'config_dir');
  my (@over, @news);
  for my $window (@{ usage_of($service, $folder)->{windows} }) {
    my ($percent, $at, $tone) = @$window{qw(percent at tone)};
    my $level = $percent >= 100 ? 2 : $percent >= 80 || $tone ? 1 : 0;
    # 戻る時刻は、聞くたびに少しずれることがあるので、10 分ごとに丸める。分からなければ、1 日に 1 回
    my $key = join "\n", $service, $folder, $$window{kind}, $$window{minutes} // '', $$window{name} // '', int((($at // (int(time / 86_400) + 1) * 86_400) + 300) / 600) + 1;
    push @over, $window if $level == 2;
    next if $level <= ($$told{$key} // 0);
    $$told{$key} = $level;
    if ($level == 2) { push @news, $window }
    else { show(t('nearTitle', name => $NAMES{$service}, window => title_of($window)), row_of($window)->{detail}) }
  }
  next unless @news || ($automatic && @over);
  # 自動で替えるのは、登録したものだけ。空いているものが無ければ、次に動いたときに、また探す
  my ($next, $used) = spare($service, $folder, $automatic);
  my $switched = $automatic && defined $next && switch_to($service, $next, $folder);
  my @advice = defined $next && ($switched || !$automatic) ? t($switched ? 'switched' : 'suggest', account => name_of($service, $next) || t('unset'), used => sprintf '%.0f%%', $used) : ();
  @news = $over[0] if $switched && !@news;
  for my $window (@news) {
    show(t('overTitle', name => $NAMES{$service}, window => title_of($window)), $$window{at} ? t('resets', time => clock($$window{at})) : (), splice @advice);
  }
}
put($place, JSON::PP->new->canonical->encode($told));

# 一番余裕のある、ほかのアカウントと、その使った割合。どれも残り少なければ、無し
sub spare {
  my ($service, $folder, $strict) = @_;
  # アカウントを分けていない人には、勧めない
  my @others = registered($service) ? grep { $_ ne $folder && !($strict && $_ eq '') } folders_of($service) : ();
  refresh(4, map { [$service, $_] } @others);
  my @free;
  for (@others) {
    my $windows = usage_of($service, $_)->{windows};
    push @free, [$_, max(map { $$_{percent} } @$windows)] if @$windows;
  }
  my ($best) = sort { $$a[1] <=> $$b[1] } grep { $$_[1] < 80 } @free;
  return $best ? @$best : ();
}
