#!/usr/bin/perl
# 打った言葉で、PR と Issue を探す（コマンドパレットと、新しいタスクの画面）。1 行に 1 つ「題<タブ>補足<タブ>操作<タブ>引数」。
#   search <言葉>          番号なら今いるリポジトリのもの、URL ならそれ、ほかは、題の言葉で、同じホストのプロジェクトから
#   search <言葉> start    選んだもので、新しいタスクを始める。探すのは、今いるリポジトリだけ
# 打った言葉は、タスクの名前など何にでもなる。関係の無い会社の GitHub に送らないように、今いるホストにだけ聞く
# gh が無い・つながらないときは、何も出さずに終わる（打つたびに動くので、理由を出し続けない。理由は、GitHub の画面に出る）
use strict;
use warnings;
use utf8;
use Encode qw(decode_utf8 encode_utf8);
use FindBin '$Bin';
use JSON::PP ();
require "$Bin/common.pl";
our ($DATA, $JSON);

# 続きを打つのを待つ時間（秒）
my $PAUSE = 0.35;
my %SHOWN = (OPEN => 'open', CLOSED => 'closed', MERGED => 'merged');

# もっと新しい頼みが来ていれば、やめる。1 文字ごとに GitHub に聞かないように
sub latest {
  my ($word) = @_;
  my $mine = "$$ $word";
  put("$DATA/search-turn", encode_utf8($mine));
  select undef, undef, undef, $PAUSE;
  return decode_utf8(slurp("$DATA/search-turn") // '') eq $mine;
}

# 今いるリポジトリと、同じホストのプロジェクトのリポジトリ
sub repositories {
  my ($here) = @_;
  my ($code, $out) = run(["$Bin/load.pl", 600, 'repos']);
  my %seen = (lc $$here{repo} => 1);
  return $$here{repo}, grep { !$seen{ lc() }++ } map { $$_{repo} } grep { $$_{host} eq $$here{host} } @{ $code ? [] : $JSON->decode($out)->{said} // [] };
}

sub found {
  my ($word, $start) = @_;
  if ($word =~ /^\s*(?:#?\d+|https:\/\/\S+)\s*$/) {
    my $one = about($word =~ s/\s//gr) or return;
    return $one;
  }
  # 打った言葉は、検索の条件（repo: や OR など）として読ませない
  my $words = join ' ', map { /[:()]|^-|^(?:OR|AND|NOT)$/ ? "\"$_\"" : $_ } grep { length } split /\s+/, $word =~ s/["\\]/ /gr;
  # 日本語は、2 文字で 1 つの言葉になる
  return if length($words =~ s/["\s]//gr) < ($words =~ /[^\x00-\x7f]/ ? 2 : 3);
  my $here = here();
  my $where = join ' OR ', map { "repo:$_" } $start ? $$here{repo} : repositories($here);
  # 始めるのは、開いているものだけ（番号で頼まれたものは、閉じていても出す）
  my $open = $start ? ' is:open' : '';
  my ($said) = graphql($$here{host}, 'find', { words => "($where) $words in:title archived:false$open sort:updated-desc" }, partial => ['search']);
  return map { { view => $$_{__typename} eq 'PullRequest' ? 'pull' : 'issue', host => $$here{host}, repo => $$_{repository}{nameWithOwner}, number => $$_{number}, title => $$_{title}, state => $$_{state} } } grep { $_ && $$_{number} } @{ $JSON->decode($said)->{data}{search}{nodes} };
}

run_main(sub {
  my ($word, $start) = @ARGV;
  $word //= '';
  return if $word !~ /\S/ || !latest($word);
  my @found = eval { found($word, $start) };
  for my $one (@found) {
    my $view = decode_utf8($JSON->encode({ (map { $_ => $$one{$_} } qw(view host repo number)), $start ? (start => JSON::PP::true) : () }));
    my $state = $$one{state} && $SHOWN{ $$one{state} };
    my $detail = join '・', $$one{repo}, $$one{view} eq 'pull' ? 'PR' : 'Issue', $state ? t("state-$state") : ();
    print encode_utf8(join("\t", map { plain($_) } "#$$one{number} $$one{title}", $detail, 'open', $view)), "\n";
  }
});
