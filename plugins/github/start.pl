#!/usr/bin/perl
# PR か Issue のタスクを作り、画面に出す。GitHub には何も書かない。引数は、JSON で
#   { task }                                      もうあるタスクを出す
#   { project, title, link, branch, pull, agent, prompt }
#     link は、つなげておく PR か Issue { view, host, repo, number, title }
#     branch は、新しく作るブランチ。pull があれば、その PR のブランチ { number, branch, base, fork, home }。どちらも無ければ、プロジェクトのフォルダで
#       home は、そのブランチのあるリポジトリ（持ち主/名前）
#     agent は、一緒に始めるプラグイン。prompt は、その初めの指示
# 出すのは、タスクの番号。知らせることがあれば、次の行に
use strict;
use warnings;
use utf8;
use Encode qw(decode_utf8 encode_utf8);
use FindBin '$Bin';
require "$Bin/common.pl";
our ($DATA, $JSON);

sub known { return defined git('rev-parse', '-q', '--verify', $_[0]) }
sub inside { my ($old, $new) = @_; return defined git('merge-base', '--is-ancestor', $old, $new) }

sub fetch {
  my ($remote, $what) = @_;
  my ($code, undef, $err) = run(['git', 'fetch', '--quiet', '--no-tags', $remote, $what], limit => 300);
  problem('fetch', detail => decode_utf8($err) =~ s/\s+\z//r) if $code;
}

# 登録してあるリモートのうち、そのリポジトリのもの。無ければ undef
sub remote_of {
  my ($here, $repo) = @_;
  for my $remote (split /\n/, git('remote') // '') {
    my ($host, $found) = repo_of(git('remote', 'get-url', $remote) // '');
    return $remote if defined $found && $host eq $$here{host} && lc $found eq lc $repo;
  }
  return undef;
}

# 手元のブランチを、取ってきたもの（$to）まで進める。手元にだけあるコミットがあれば、そのまま使う。返すのは、知らせること
sub forward {
  my ($name, $to) = @_;
  my $mine = "refs/heads/$name";
  return undef if inside($to, $mine);
  return t('start-behind', branch => $name) unless inside($mine, $to);
  # 使っている worktree があれば、git が断る。そのブランチは、アプリも断り、どこで使っているかを言う
  run(['git', 'fetch', '--quiet', '.', "$to:$mine"]);
  return undef;
}

# PR のブランチを取る。返すのは、「task add --checkout」に渡す名前と、知らせること
sub fetch_pull {
  my ($pull) = @_;
  my $here = here();
  my ($name, $number) = @$pull{qw(branch number)};
  problem('gone') if $name !~ m{^[^\s~^:?*\[\\\x00-\x1f-][^\s~^:?*\[\\\x00-\x1f]*$} || $number !~ /^\d+$/;
  my $local = "refs/heads/$name";
  # 自分のフォークから出したものなど、そのリポジトリを登録してあれば、そこから取る。そのまま送れる
  my $remote = $$pull{fork} ? remote_of($here, $$pull{home} // '') : $$here{remote};
  # フォークの main など、元のリポジトリにもある名前とは、分ける
  my $twin = $$pull{fork} && $name eq ($$pull{base} // '');
  if (defined $remote && !$twin) {
    my $sent = "refs/remotes/$remote/$name";
    fetch($remote, "+$local:$sent");
    # 手元に無ければ、アプリが作る（送り先も付く）
    return "$remote/$name" unless known($local);
    # 同じ名前の、別のブランチではないか
    my $same = !$$pull{fork} || (git('config', '--get', "branch.$name.remote") // '') eq $remote || inside($sent, $local) || inside($local, $sent);
    return ($name, forward($name, $sent)) if $same;
  }
  # ほかの人のフォークからのものは、GitHub が用意している名前で取る
  my $head = "refs/pull/$number/head";
  $name = "pull/$number/$name" if $twin || (known($local) && (git('config', '--get', "branch.$name.merge") // '') ne $head);
  my $kept = "refs/github/pull/$number";
  fetch($$here{remote}, "+$head:$kept");
  my $note;
  if (known("refs/heads/$name")) { $note = forward($name, $kept) }
  else {
    run(['git', 'branch', '--no-track', '--', $name, $kept]);
    # サイドパネルが、名前ではなく番号で PR を見つけられるように（gh pr checkout と同じ）
    run(['git', 'config', "branch.$name.remote", $$here{remote}]);
    run(['git', 'config', "branch.$name.merge", $head]);
  }
  run(['git', 'update-ref', '-d', $kept]);
  return ($name, $note);
}

run_main(sub {
  my $ask = $JSON->decode(encode_utf8($ARGV[0] // '{}'));
  my ($task, $branch, $note) = $$ask{task};
  if (!defined $task) {
    my ($project) = grep { $$_{id} == $$ask{project} } @{ app_json('project', 'list') };
    problem('gone') unless $project && chdir $$project{path};
    my @words = ('--project', $$project{id});
    if ($$ask{pull}) {
      ($branch, $note) = fetch_pull($$ask{pull});
      push @words, '--checkout', $branch;
    } elsif (($$ask{branch} // '') ne '') {
      push @words, '--branch', $$ask{branch};
    }
    push @words, '--agent', $$ask{agent}, '--prompt', $$ask{prompt} // '' if ($$ask{agent} // '') ne '';
    # 大きなリポジトリの worktree は、作るのに何分もかかる
    our $PATIENCE;
    $task = do { local $PATIENCE = 3600; app('task', 'add', @words, '--', $$ask{title}) };
    my $links = links();
    # もう無いタスクのものは、残さない
    my %there = map { $$_{id} => 1 } @{ app_json('task', 'list') };
    delete $$links{$_} for grep { !$there{$_} } keys %$links;
    $$links{$task} = [$$ask{link}] if $$ask{link};
    put("$DATA/links.json", $JSON->encode($links));
  }
  app('task', 'open', $task);
  print encode_utf8(join "\n", $task, $note // ()), "\n";
});
