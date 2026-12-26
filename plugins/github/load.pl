#!/usr/bin/perl
# ページに渡すもの（JSON）。何も書き換えない。
# 引数は、保存してあるものを使ってよい秒数（kept なら、聞かずに、保存してあるものだけ）・名前・名前ごとの引数。
# 返すのは { here: 今いるブランチ, said: GitHub の返事, at: 聞いた時刻, problem: 聞けなかった理由 }。said は大きいので、中を読まずに、そのまま渡す
use strict;
use warnings;
use utf8;
use Cwd 'getcwd';
use Digest::MD5 'md5_hex';
use Encode qw(decode_utf8 encode_utf8);
use FindBin '$Bin';
use JSON::PP ();
require "$Bin/common.pl";
our ($DATA, $JSON);

# プッシュの前に確かめるか（設定）
sub confirms { return env('PLUGIN_CONFIRM_PUSH') eq 'false' ? JSON::PP::false : JSON::PP::true }

# 今いるブランチの、まだ PR にしていない分。$default は、リポジトリの既定のブランチ
sub work {
  my ($here, $default) = @_;
  my ($sent, $base) = ("refs/remotes/$$here{to}/$$here{head}", $$here{base} // $default);
  my $count = sub { my $said = git('rev-list', '--count', @_); return defined $said ? $said + 0 : undef };
  my %work = (
    base => $base,
    oid => git('rev-parse', '-q', '--verify', 'HEAD'),
    # まだ送っていないコミットと、送り先にだけあるコミット。1 度も送っていなければ undef
    unsent => $count->("$sent..HEAD"),
    behind => $count->("HEAD..$sent"),
    sent => git('rev-parse', '-q', '--verify', $sent),
    tree => tree(),
  );
  return \%work unless defined $base;
  my $from = "refs/remotes/$$here{remote}/$base..HEAD";
  $work{count} = $count->($from);
  $work{commits} = [map { my ($title, $body) = split /\x1f/; { title => $title =~ s/^\n//r, body => ($body // '') =~ s/\s+\z//r } } split /\x1e/, git('log', '-30', '--reverse', '--format=%s%x1f%b%x1e', $from) // ''];
  return \%work;
}

# 名前 → 引数を受け取り、{ host, key: 保存するときの見分け, ask: 聞く関数, here, more: 返事を見てから足すもの } を返すもの
my %LOADING = (
  side => sub {
    my $here = here();
    my ($owner, $name) = split /\//, $$here{repo};
    my $known = $$here{pull};
    $$here{links} = links()->{ env('TASK_ID') } // [];
    return {
      host => $$here{host},
      key => [@$here{qw(repo branch head)}, $known // ''],
      here => $here,
      # どのブランチにもいなければ、名前の無いブランチとして聞く（何も見つからない）
      ask => sub { graphql($$here{host}, [qw(side part-place part-pull part-merging part-checks)], { owner => $owner, name => $name, branch => $$here{head}, pull => $known // 0, known => $known ? JSON::PP::true : JSON::PP::false }, partial => ['repository']) },
      more => sub {
        my ($said) = @_;
        $$here{place} = draft_name($here);
        my ($default) = $said =~ /"defaultBranchRef":\{"name":("(?:[^"\\]|\\.)*")\}/;
        $$here{confirm} = confirms();
        # Issue を紐付けていなければ、PR の番号を、タスクに付ける（タブの名前になる）。選び方は page/pull.js と同じ
        if ($said && !@{ $$here{links} } && env('TASK_ID') ne '') {
          my $repository = $JSON->decode($said)->{data}{repository} // {};
          my ($pull) = grep { $_ } $$repository{pullRequest}, grep { lc($$_{headRepositoryOwner}{login} // '') eq lc((split /\//, $$here{from})[0]) } @{ $$repository{pullRequests}{nodes} // [] };
          eval { app('task', 'label', env('TASK_ID'), "#$$pull{number}") } if $pull;
        }
        $$here{work} = work($here, $default && $JSON->decode("[$default]")->[0]);
      },
    };
  },

  # 今いるブランチとコミット、手元の変更。何度も確かめるので、GitHub には聞かない。引数は、送り先のリモートとブランチ
  head => sub {
    my ($to, $head) = @_;
    return { host => '', key => [getcwd()], ask => sub { $JSON->encode({ branch => git('symbolic-ref', '--short', '-q', 'HEAD') // '', oid => git('rev-parse', '-q', '--verify', 'HEAD'), sent => git('rev-parse', '-q', '--verify', "refs/remotes/$to/$head"), confirm => confirms(), tree => tree() }) } };
  },

  # PR を作る画面で選ぶもの。引数は、ホスト・リポジトリ
  compose => sub {
    my ($host, $repo) = @_;
    my ($owner, $name) = split /\//, $repo;
    return { host => $host, key => [$repo], ask => sub { graphql($host, 'compose', { owner => $owner, name => $name }, partial => ['repository']) } };
  },

  # プロジェクトのリポジトリ。[{ project, name, host, repo }]
  repos => sub {
    return {
      host => '',
      key => [],
      ask => sub {
        my @found;
        for my $project (@{ app_json('project', 'list') }) {
          chdir $$project{path} or next;
          my $here = eval { here() } or next;
          push @found, { project => $$project{id}, name => $$project{name}, host => $$here{host}, repo => $$here{repo} };
        }
        return $JSON->encode(\@found);
      },
    };
  },

  # 一覧。引数は、ホスト・検索の言葉・続きの場所（無ければ空）・リポジトリ…
  search => sub {
    my ($host, $words, $after, @repos) = @_;
    $words = '(' . join(' OR ', map { "repo:$_" } @repos) . ") $words" if @repos;
    return {
      host => $host,
      key => [$words, $after],
      ask => sub { graphql($host, [qw(search part-pull part-issue)], { words => $words, after => $after eq '' ? undef : $after }, partial => ['search']) },
    };
  },

  # PR 1 つ。引数は、ホスト・リポジトリ・番号・前の分を読むなら、その場所
  pull => sub {
    my ($host, $repo, $number, $before) = @_;
    my ($owner, $name) = split /\//, $repo;
    return {
      host => $host,
      key => [$repo, $number, $before // ''],
      ask => sub { graphql($host, [qw(pull part-place part-pull part-merging part-checks)], { owner => $owner, name => $name, number => $number + 0, before => $before }, partial => ['repository', 'pullRequest']) },
    };
  },

  # Issue 1 つ。引数は、pull と同じ
  issue => sub {
    my ($host, $repo, $number, $before) = @_;
    my ($owner, $name) = split /\//, $repo;
    return {
      host => $host,
      key => [$repo, $number, $before // ''],
      ask => sub { graphql($host, [qw(issue part-issue)], { owner => $owner, name => $name, number => $number + 0, before => $before }, partial => ['repository', 'issue']) },
    };
  },

  # 落ちたジョブの記録。引数は、ホスト・リポジトリ・ジョブの番号
  log => sub {
    my ($host, $repo, $job) = @_;
    problem('gone') unless $job =~ /^\d+$/;
    return { host => $host, key => [$repo, $job], ask => sub { $JSON->encode(log_of($host, "repos/$repo/actions/jobs/$job")) } };
  },
);

# 記録の長さの上限（行）
my $LINES = 400;

# ジョブの記録のうち、落ちたステップの分。{ step: ステップの名前, lines: [{ text, error }], cut: 前を切ったか }
sub log_of {
  my ($host, $job) = @_;
  my ($about) = api($host, [$job]);
  my @failed = grep { ($$_{conclusion} // '') =~ /^(?:failure|timed_out|cancelled)$/ } @{ $JSON->decode($about)->{steps} // [] };
  my ($bytes) = api($host, ["$job/logs"], limit => 60);
  my (@lines, $last);
  for (split /\r?\n/, decode_utf8($bytes)) {
    s/^\x{feff}//;
    my ($at, $text) = /^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)\S* ?(.*)$/s ? ($1, $2) : ($last, $_);
    $last = $at;
    # ステップの時刻は 1 秒ごとなので、境目の 1 秒は、隣のステップの行も入る
    next if @failed && !grep { defined $at && $at ge ($$_{started_at} // '') =~ s/Z$//r && $at le ($$_{completed_at} // '~') =~ s/Z$//r } @failed;
    $text =~ s/\e\[[0-9;?]*[A-Za-z]//g;
    $text =~ s/[\x00-\x08\x0b-\x1f\x7f]//g;
    next if $text =~ /^##\[(?:endgroup|debug)\]/;
    my $error = $text =~ s/^##\[error\]//;
    $text =~ s/^##\[(?:group|command|warning|notice|section)\]//;
    push @lines, { text => $text, $error ? (error => JSON::PP::true) : () };
  }
  # 片付けの行は要らないので、最後のエラーまで
  my ($end) = grep { $lines[$_]{error} } reverse 0 .. $#lines;
  $#lines = $end if defined $end;
  my $cut = @lines > $LINES;
  @lines = @lines[-$LINES .. -1] if $cut;
  return { step => join(', ', map { $$_{name} } @failed), lines => \@lines, cut => $cut ? JSON::PP::true : JSON::PP::false };
}

# ページに渡す、できなかった理由
sub told {
  my ($problem) = @_;
  return { kind => 'failed', text => reason($problem) } unless ref $problem;
  return { %$problem, text => reason($problem) };
}

# 古い返事を消す。1 日に 1 回
sub sweep {
  my ($folder) = @_;
  return if fresh("$folder/swept", 86400);
  put("$folder/swept", '');
  unlink grep { !fresh($_, 7 * 86400) } glob "\Q$folder\E/*";
}

my ($most, $name, @words) = @ARGV;
my (%answer, $said);
eval {
  my $loading = $LOADING{ $name // '' } or die "unknown: $name\n";
  my $one = $loading->(@words);
  $answer{here} = $$one{here} if $$one{here};
  mkdir "$DATA/cache";
  my $place = "$DATA/cache/$name-" . md5_hex(encode_utf8(join "\0", env('PLUGIN_CONFIG_DIR'), $$one{host}, @{ $$one{key} }));
  if ($most ne 'kept' && !fresh($place, $most)) {
    my $asked = eval {
      my ($body) = $$one{ask}->();
      put($place, $body);
      sweep("$DATA/cache");
      1;
    };
    # 聞けなくても、前の返事があれば、それも渡す
    $answer{problem} = told($@) unless $asked;
  }
  $said = slurp($place);
  $answer{at} = time - age($place) if defined $said;
  $$one{more}->($said // '') if $$one{more};
  1;
} or $answer{problem} = told($@);
my $text = $JSON->encode(\%answer);
$text = substr($text, 0, -1) . (%answer ? ',' : '') . '"said":' . $said . '}' if defined $said;
binmode STDOUT;
print $text;
