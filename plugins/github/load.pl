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
    changed => scalar(split /\n/, git('status', '--porcelain') // ''),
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
    return {
      host => $$here{host},
      key => [@$here{qw(repo branch head)}, $known // ''],
      here => $here,
      # どのブランチにもいなければ、名前の無いブランチとして聞く（何も見つからない）
      ask => sub { graphql($$here{host}, [qw(side part-place part-pull part-merging part-checks part-doing)], { owner => $owner, name => $name, branch => $$here{head}, pull => $known // 0, known => $known ? JSON::PP::true : JSON::PP::false }, partial => ['repository']) },
      more => sub {
        my ($said) = @_;
        $$here{place} = draft_name($here);
        my ($default) = $said =~ /"defaultBranchRef":\{"name":("(?:[^"\\]|\\.)*")\}/;
        $$here{work} = work($here, $default && $JSON->decode("[$default]")->[0]);
        # 新しい PR を、初めから下書きにするか（設定）
        $$here{draft} = env('PLUGIN_DRAFT') eq 'true' ? JSON::PP::true : JSON::PP::false;
      },
    };
  },

  # 今いるブランチとコミット。何度も確かめるので、軽く
  head => sub { return { host => '', key => [getcwd()], ask => sub { $JSON->encode({ branch => git('symbolic-ref', '--short', '-q', 'HEAD') // '', oid => git('rev-parse', '-q', '--verify', 'HEAD') }) } } },

  # PR を作る画面で選ぶもの。引数は、ホスト・リポジトリ
  compose => sub {
    my ($host, $repo) = @_;
    my ($owner, $name) = split /\//, $repo;
    return { host => $host, key => [$repo], ask => sub { graphql($host, 'compose', { owner => $owner, name => $name }, partial => ['repository']) } };
  },

  # GitHub Projects の一覧。引数は、「ホスト/持ち主」…。[{ host, owner, id, number, title, url }]
  projects => sub {
    my (@owners) = @_;
    return { host => '', key => [@owners], ask => sub {
      my (%seen, @found);
      for (@owners) {
        my ($host, $owner) = split /\//;
        my ($said) = graphql($host, 'projects', { owner => $owner }, partial => ['viewer']);
        my $data = $JSON->decode($said)->{data};
        for my $one (map { @{ ($$_{projectsV2} // {})->{nodes} // [] } } grep { $_ } @$data{qw(repositoryOwner viewer)}) {
          next if !$one || $$one{closed} || $seen{ $$one{id} }++;
          my ($of) = $$one{url} =~ m{/(?:orgs|users)/([^/]+)/};
          push @found, { host => $host, owner => $of // $owner, map { $_ => $$one{$_} } qw(id number title url) };
        }
      }
      return $JSON->encode(\@found);
    } };
  },

  # GitHub Projects 1 つの、欄と見方。引数は、ホストと ID
  project => sub { my ($host, $id) = @_; return { host => $host, key => [$id], ask => sub { graphql($host, 'project', { id => $id }, partial => ['node']) } } },

  # その中身。引数は、ホスト・ID・絞り込む言葉。100 ずつの返事の配列
  cards => sub {
    my ($host, $id, $words) = @_;
    return { host => $host, key => [$id, $words // ''], ask => sub {
      my (@pages, $after);
      for (1 .. 10) {
        my ($said) = graphql($host, 'cards', { id => $id, words => $words // '', after => $after }, partial => ['node'], limit => 60);
        push @pages, $said;
        my $info = $JSON->decode($said)->{data}{node}{items}{pageInfo};
        last unless $$info{hasNextPage};
        $after = $$info{endCursor};
      }
      return '[' . join(',', @pages) . ']';
    } };
  },

  # 選ぶ一覧。引数は、ホスト・リポジトリ・種類（labels・assignees・reviewers）・探す言葉
  choices => sub {
    my ($host, $repo, $kind, $words) = @_;
    my ($owner, $name) = split /\//, $repo;
    my $flag = sub { $_[0] ? JSON::PP::true : JSON::PP::false };
    # チームは、組織のものだけにあり、gh の権限によっては見えない。見えなくても、人は選べる
    return { host => $host, key => [$repo, $kind, $words], ask => sub { graphql($host, 'choices', { owner => $owner, name => $name, words => $words, labels => $flag->($kind eq 'labels'), people => $flag->($kind ne 'labels'), teams => $flag->($kind eq 'reviewers') }, partial => ['repository']) } };
  },

  # そのリポジトリで仕事をしているタスクと、一緒に始められるエージェント。引数は、ホスト・リポジトリ
  tasks => sub {
    my ($host, $repo) = @_;
    return { host => '', key => [$host, $repo], ask => sub { $JSON->encode(tasks_of($host, $repo)) } };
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
      ask => sub { graphql($host, [qw(pull part-place part-pull part-merging part-checks part-talk part-doing)], { owner => $owner, name => $name, number => $number + 0, before => $before }, partial => ['repository', 'pullRequest']) },
    };
  },

  # 変わったファイルと差分。引数は、ホスト・リポジトリ・番号・見ているコミット・マージ先（変わったら、読み直す）。100 ずつの配列の、配列
  files => sub {
    my ($host, $repo, $number, @version) = @_;
    return {
      host => $host,
      key => [$repo, $number, @version],
      ask => sub {
        my @pages;
        for my $page (1 .. 30) {
          my ($body, $header) = api($host, ["repos/$repo/pulls/$number/files?per_page=100&page=$page"], limit => 60);
          push @pages, $body;
          last unless ($$header{link} // '') =~ /rel="next"/;
        }
        # 返ってくるのは、いつも先端の差分。頼まれたコミットのものでなければ、使わない（行がずれたまま、コメントを付けてしまう）
        my ($now) = api($host, ["repos/$repo/pulls/$number"]);
        problem('moved-head') unless $JSON->decode($now)->{head}{sha} eq $version[0];
        return '[' . join(',', @pages) . ']';
      },
    };
  },

  # 「確認済み」の印の付いたファイル。[{ path, viewerViewedState }]
  viewed => sub {
    my ($host, $repo, $number) = @_;
    my ($owner, $name) = split /\//, $repo;
    return {
      host => $host,
      key => [$repo, $number],
      ask => sub {
        my (@files, $after);
        for (1 .. 30) {
          my ($said) = graphql($host, 'viewed', { owner => $owner, name => $name, number => $number + 0, after => $after });
          my $files = $JSON->decode($said)->{data}{repository}{pullRequest}{files};
          push @files, @{ $$files{nodes} };
          last unless $$files{pageInfo}{hasNextPage};
          $after = $$files{pageInfo}{endCursor};
        }
        return $JSON->encode(\@files);
      },
    };
  },

  # ファイルの中身。差分に出ていない前後の行を見せる。引数は、ホスト・リポジトリ・コミット・パス
  text => sub {
    my ($host, $repo, $oid, $path) = @_;
    my $place = join '/', map { s/([^\w.-])/sprintf '%%%02X', ord $1/ger } split /\//, encode_utf8($path);
    return { host => $host, key => [$repo, $oid, $path], ask => sub {
      my ($bytes) = api($host, ['-H', 'Accept: application/vnd.github.raw+json', "repos/$repo/contents/$place?ref=$oid"], limit => 60);
      return $JSON->encode({ lines => [split /\r?\n/, decode_utf8($bytes), -1] });
    } };
  },

  # マージ先から、何コミット遅れているか。引数は、ホスト・リポジトリ・マージ先・コミット
  behind => sub {
    my ($host, $repo, $base, $oid) = @_;
    my ($owner, $name) = split /\//, $repo;
    return { host => $host, key => [$repo, $base, $oid], ask => sub { graphql($host, [\'query ($owner: String!, $name: String!, $base: String!, $oid: String!) { repository(owner: $owner, name: $name) { ref(qualifiedName: $base) { compare(headRef: $oid) { behindBy } } } }'], { owner => $owner, name => $name, base => "refs/heads/$base", oid => $oid }) } };
  },

  # GitHub Actions の実行が残したファイル。引数は、ホスト・リポジトリ・実行の番号…。[{ artifacts: […] }, …]
  artifacts => sub {
    my ($host, $repo, @runs) = @_;
    problem('gone') if grep { !/^\d+$/ } @runs;
    # 1 つずつ聞くので、多すぎるときは、新しいほうから
    @runs = (sort { $b <=> $a } @runs)[0 .. ($#runs < 9 ? $#runs : 9)];
    return { host => $host, key => [$repo, @runs], ask => sub { '[' . join(',', map { (api($host, ["repos/$repo/actions/runs/$_/artifacts?per_page=100"]))[0] } @runs) . ']' } };
  },

  # コメント 1 つ。引数は、ホストと ID
  comment => sub { my ($host, $id) = @_; return { host => $host, key => [$id], ask => sub { graphql($host, [qw(comment part-talk)], { id => $id }) } } },

  # コメントや本文の、元の文。引数は、ホストと ID
  source => sub { my ($host, $id) = @_; return { host => $host, key => [$id], ask => sub { graphql($host, 'source', { id => $id }) } } },

  # マージのコミットに付ける、初めの文。引数は、ホスト・リポジトリ・番号
  merge => sub {
    my ($host, $repo, $number) = @_;
    my ($owner, $name) = split /\//, $repo;
    return { host => $host, key => [$repo, $number], ask => sub { graphql($host, 'merge', { owner => $owner, name => $name, number => $number + 0 }) } };
  },

  # 打っている途中の @ と # を補う。引数は、ホスト・リポジトリ・印・打った文字
  complete => sub {
    my ($host, $repo, $mark, $typed) = @_;
    my ($owner, $name) = split /\//, $repo;
    my $words = "repo:$repo sort:updated-desc " . (($typed =~ s/["\\:]//gr) || 'is:open');
    return { host => $host, key => [$repo, $mark, $typed], ask => sub { $mark eq '@' ? graphql($host, 'people', { owner => $owner, name => $name, words => $typed }) : graphql($host, 'numbers', { words => $words }) } };
  },

  # Issue 1 つ。引数は、pull と同じ
  issue => sub {
    my ($host, $repo, $number, $before) = @_;
    my ($owner, $name) = split /\//, $repo;
    return {
      host => $host,
      key => [$repo, $number, $before // ''],
      ask => sub { graphql($host, [qw(issue part-issue part-talk)], { owner => $owner, name => $name, number => $number + 0, before => $before }, partial => ['repository', 'issue']) },
    };
  },

  # 落ちたジョブの記録。引数は、ホスト・リポジトリ・ジョブの番号
  log => sub {
    my ($host, $repo, $job) = @_;
    problem('gone') unless $job =~ /^\d+$/;
    return { host => $host, key => [$repo, $job], ask => sub { $JSON->encode(log_of($host, "repos/$repo/actions/jobs/$job")) } };
  },
);

# そのリポジトリのプロジェクト・タスク（ブランチと、つながっている PR・Issue）・始められるエージェント
sub tasks_of {
  my ($host, $repo) = @_;
  my (@projects, %own);
  for my $project (@{ app_json('project', 'list') }) {
    chdir $$project{path} or next;
    my $here = eval { here() } or next;
    next unless $$here{host} eq $host && lc $$here{repo} eq lc $repo;
    push @projects, { id => $$project{id}, name => $$project{name} };
    $own{ $$project{id} } = $$project{path};
  }
  my $links = links();
  my @tasks;
  for my $task (grep { defined $own{ $$_{project} } } @{ app_json('task', 'list') }) {
    # 自分の worktree で作業しているものだけ、ブランチで見分けられる
    my $branch = defined $$task{folder} && $$task{folder} ne '' && chdir($$task{folder}) ? git('symbolic-ref', '--short', '-q', 'HEAD') : undef;
    push @tasks, { id => $$task{id}, title => $$task{title}, project => $$task{project}, branch => $branch, away => ($$task{place} // '') eq 'archived' ? JSON::PP::true : JSON::PP::false, links => $$links{ $$task{id} } // [] };
  }
  my @agents = map { { id => $$_{id}, name => $$_{name} } } grep { my $plugin = $_; $$plugin{enabled} && grep { $$_{prompt} } @{ $$plugin{commands} // [] } } @{ app_json('plugin', 'list') };
  return { projects => \@projects, tasks => \@tasks, agents => \@agents };
}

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
