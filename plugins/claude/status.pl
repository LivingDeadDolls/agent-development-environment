#!/usr/bin/perl
# claude がステータスラインに渡す JSON（引数。https://code.claude.com/docs/en/statusline）を、見出しに出す形にして、今いるタブに付ける
# （terminal/status.pl から呼ばれる）。どの項目も、無いことがある
use strict;
use warnings;
use utf8;
use JSON::PP;

sub show { exec $ENV{TASK_CLI}, 'tab', 'info', $ENV{TASK_TAB}, @_ }
show('') if $ENV{PLUGIN_SESSION_INFO} eq 'false';

my $now = decode_json($ARGV[0]);
my $ja = $ENV{TASK_LANGUAGE} eq 'ja';

# 最初の指示の、先頭の一文。会話の名前が付くまでの間に使う
sub asked {
  my ($file) = @_;
  return unless defined $file;
  utf8::encode($file);
  open my $fh, '<', $file or return;
  while (<$fh>) {
    next unless /"type":"user"/;
    my $line = eval { decode_json($_) } or next;
    next if ($line->{type} // '') ne 'user' || $line->{isMeta} || $line->{isSidechain};
    my $content = $line->{message}{content};
    for my $text (ref $content ? map { $_->{text} // '' } @$content : $content // '') {
      # < で始まるのは、コマンドや、アプリが足したもの
      next if $text =~ /^\s*</ || $text !~ /^[\s#]*(\S.*)/;
      my $first = $1;
      $first =~ s/(?:(?<=[。！？])|(?<=[.!?])(?=\s)).*//;
      return $first;
    }
  }
  return;
}

sub commas { my $n = reverse int shift; $n =~ s/(\d{3})(?=\d)/$1,/g; return scalar reverse $n }
sub percent { sprintf '%.0f%%', shift }
# 値が分からないものは、出さない
sub item { my ($title, $key, $value, %more) = @_; return defined $value ? { title => $title, $key => $value, %more } : () }

my $context = $now->{context_window} // {};
my $cache = $now->{prompt_cache} // {};
my $limits = $now->{rate_limits} // {};
my $spent = $now->{cost}{total_duration_ms};
my ($tokens, $size) = @$context{qw(total_input_tokens context_window_size)};
my $used = sub { my $n = shift; defined $n ? percent($n) : undef };
my $model = join ' / ', grep { defined } $now->{model}{display_name}, $now->{effort}{level};

my %heading = (
  items => [
    item($ja ? 'モデル' : 'Model', text => length $model ? $model : undef, alone => JSON::PP::true),
    item($ja ? 'コンテキスト' : 'Context', text => $used->($context->{used_percentage})),
    item('5h', text => $used->($limits->{five_hour}{used_percentage})),
    item('7d', text => $used->($limits->{seven_day}{used_percentage})),
    item($ja ? 'キャッシュ' : 'Cache', until => $cache->{expires_at} && int $cache->{expires_at}),
  ],
  more => [
    item($ja ? 'トークン数' : 'Tokens', text => $tokens && $size ? commas($tokens) . ' / ' . commas($size) : undef),
    item($ja ? 'キャッシュのヒット率' : 'Cache hit rate', text => defined $cache->{hit_ratio} ? percent(100 * $cache->{hit_ratio}) : undef),
    item($ja ? '経過時間' : 'Elapsed', since => defined $spent ? int(time - $spent / 1000) : undef),
    item($ja ? 'セッション ID' : 'Session ID', text => $now->{session_id}),
    item($ja ? 'バージョン' : 'Version', text => $now->{version}),
  ],
);
my $name = $now->{session_name} // asked($now->{transcript_path});
$heading{name} = $name if defined $name;
show(encode_json(\%heading));
