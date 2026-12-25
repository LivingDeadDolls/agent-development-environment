#!/usr/bin/perl
# GitHub に書き込む。動くのは、ページで中身を見て押したときだけ（plugin.toml の page_only。CLI とほかのプラグインからは、アプリが断る）。
# 引数は、することと中身の JSON { act, host, … }。書いたものを JSON で返す
use strict;
use warnings;
use utf8;
use Encode qw(decode_utf8 encode_utf8);
use FindBin '$Bin';
use JSON::PP ();
require "$Bin/common.pl";
our ($DATA, $JSON);

sub flag { return $_[0] ? JSON::PP::true : JSON::PP::false }

# GraphQL の mutation。どれも、名前(input: 名前Input) の形をしている。$back は、返してもらう項目
sub mutate {
  my ($host, $name, $input, $back) = @_;
  my $type = ucfirst($name) . 'Input';
  my ($said) = graphql($host, [\"mutation (\$input: $type!) { $name(input: \$input) { $back } }"], { input => $input }, limit => 60);
  return $JSON->decode($said)->{data}{$name};
}

# ターミナルで打ったときと同じ環境変数。送る前に動くもの（pre-push）は、利用者が .zshrc などで足した場所のコマンドを使う
sub shell_env {
  my ($code, $out) = run([env('SHELL') || '/bin/zsh', '-lic', 'echo; echo ---env---; /usr/bin/env -0'], limit => 20);
  my ($all) = $out =~ /\n---env---\n(.*)\z/s or return {};
  return { map { my ($name, $value) = split /=/, decode_utf8($_), 2; $name =~ /^(?:TASK_\w+|PWD|OLDPWD|SHLVL|_)$/ || !defined $value ? () : ($name => $value) } split /\0/, $all };
}

# 見せたコミットを、送り先のブランチに送る。もう送ってあれば、何もしない。強制はしない。
# HEAD で送ると、シェルを待つ間にエージェントがコミットしたものまで、公開してしまう
sub push_head {
  my ($here, $oid) = @_;
  my $sent = "refs/remotes/$$here{to}/$$here{head}";
  return if defined git('merge-base', '--is-ancestor', $oid, $sent);
  my ($code, $out, $err) = run(['git', 'push', $$here{to}, "$oid:refs/heads/$$here{head}"], limit => 600, env => shell_env());
  problem('push', detail => substr(decode_utf8($err) =~ s/\s+\z//r, -2000)) if $code;
  # git push -u と同じ。コミットの番号で送ると、付かない
  run(['git', 'branch', '--set-upstream-to', "$$here{to}/$$here{head}", $$here{branch}]);
}

# 決めた言葉のどれか。違えば、送らない
sub one_of {
  my ($word, @all) = @_;
  my ($found) = grep { $_ eq ($word // '') } @all;
  return $found // die 'unknown: ' . ($word // '') . "\n";
}

# REST で書き込む。返事に中身は無い
sub post { my ($host, $path) = @_; api($host, ['--method', 'POST', $path], limit => 60) }

# 行のコメント 1 つ。何行かへのものは start がある。line が無ければ、ファイル全体へのもの
sub thread_of {
  my ($one) = @_;
  my $side = one_of($$one{side}, 'LEFT', 'RIGHT');
  return { path => $$one{path}, body => $$one{body}, line => $$one{line} + 0, side => $side, defined $$one{start} ? (startLine => $$one{start} + 0, startSide => $side) : () };
}

# PR の先端が、見せたものと同じか。違えば、見ていないコミットのことなので、しない
sub still {
  my ($host, $id, $oid) = @_;
  my ($said) = graphql($host, [\'query ($id: ID!) { node(id: $id) { ... on PullRequest { headRefOid } } }'], { id => $id });
  problem('moved-head') unless ($JSON->decode($said)->{data}{node}{headRefOid} // '') eq $oid;
}

# 貼り付けた画像（attach.pl が手元に置いたもの。文の中では attached:<名前>）を GitHub に送り、その URL に替える。
# 送り先は、gh の --attach と同じ。送るのは、文を送るために押したとき
my @used;
sub with_images {
  my ($ask, $text) = @_;
  my %url;
  for my $id (($text // '') =~ /\(attached:([\w-]+)\)/g) {
    $url{$id} //= do {
      my ($file) = grep { -f } glob "\Q$DATA\E/attach/$id.*";
      problem('image-gone') unless defined $file;
      my $kind = $file =~ s/.*\.//r;
      problem('image-host') unless $$ask{host} eq 'github.com' || $$ask{host} =~ /\.ghe\.com$/;
      my ($about) = api($$ask{host}, ["repos/" . repo_name($$ask{repo})]);
      my $place = "https://uploads.$$ask{host}/user-attachments/assets?name=image.$kind&content_type=image%2F" . ($kind eq 'jpg' ? 'jpeg' : $kind) . '&repository_id=' . $JSON->decode($about)->{id};
      my ($said) = eval { api($$ask{host}, ['--method', 'POST', '-H', 'Content-Type: application/octet-stream', '-H', 'Accept: application/vnd.github+json', '--input', $file, $place], limit => 120) } or problem('image', detail => reason($@));
      push @used, $file;
      $JSON->decode($said)->{url};
    };
  }
  return $text && $text =~ s/\(attached:([\w-]+)\)/($url{$1})/gr;
}

# REST の道に入れてよい「持ち主/名前」か
sub repo_name { return ($_[0] // '') =~ m{^([\w.-]+/[\w.-]+)$} ? $1 : problem('gone') }

# ブランチを消す。それをマージ先にしている PR があれば、消さない（消すと、GitHub がその PR を閉じる）
sub drop_branch {
  my ($ask) = @_;
  my ($owner, $name) = split /\//, repo_name($$ask{'head-repo'});
  my ($said) = graphql($$ask{host}, [\'query ($owner: String!, $name: String!, $branch: String!) { repository(owner: $owner, name: $name) { pullRequests(states: OPEN, baseRefName: $branch, first: 1) { nodes { number } } } }'], { owner => $owner, name => $name, branch => $$ask{branch} });
  my ($other) = @{ $JSON->decode($said)->{data}{repository}{pullRequests}{nodes} };
  problem('stacked', number => $$other{number}, branch => $$ask{branch}) if $other;
  return mutate($$ask{host}, 'deleteRef', { refId => $$ask{ref} }, 'clientMutationId');
}

# 送り終えた書きかけを消す。ページの側で消すと、送った直後に閉じたときに残って、もう一度送れてしまう。
# forget は、覚えた名前。sent は、覚えた並びのうち、送ったものの id（{ 名前 → [id…] }）
sub forget {
  my ($ask) = @_;
  my $place = sub { $_[0] =~ /^[\w=-]{1,120}$/ ? "$DATA/kept/$_[0].json" : die "unknown: $_[0]\n" };
  unlink map { $place->($_) } @{ $$ask{forget} // [] };
  change_rows($place->($_), map { [$_] } @{ $$ask{sent}{$_} }) for keys %{ $$ask{sent} // {} };
}

# 直し始めた後に、ほかの人が変えていれば、その文。変えていなければ undef。was は、直し始めたときの文
sub changed {
  my ($ask) = @_;
  my $key = defined $$ask{title} ? 'title' : 'body';
  my ($said) = graphql($$ask{host}, [\'query ($id: ID!) { node(id: $id) { ... on Comment { body } ... on PullRequest { title } ... on Issue { title } } }'], { id => $$ask{id} });
  my $now = $JSON->decode($said)->{data}{node}{$key} // '';
  return $now =~ s/\r\n/\n/gr eq $$ask{was} =~ s/\r\n/\n/gr ? undef : $now;
}

my %WRITING = (
  # 会話
  comment => sub { my ($ask) = @_; mutate($$ask{host}, 'addComment', { subjectId => $$ask{id}, body => $$ask{body} }, 'clientMutationId') },
  reply => sub { my ($ask) = @_; mutate($$ask{host}, 'addPullRequestReviewThreadReply', { pullRequestReviewThreadId => $$ask{thread}, body => $$ask{body} }, 'clientMutationId') },
  resolve => sub { my ($ask) = @_; mutate($$ask{host}, $$ask{on} ? 'resolveReviewThread' : 'unresolveReviewThread', { threadId => $$ask{thread} }, 'clientMutationId') },
  react => sub { my ($ask) = @_; mutate($$ask{host}, $$ask{on} ? 'addReaction' : 'removeReaction', { subjectId => $$ask{id}, content => $$ask{content} }, 'clientMutationId') },
  edit => sub {
    my ($ask) = @_;
    my ($name, $id) = @{ { comment => ['updateIssueComment', 'id'], review => ['updatePullRequestReview', 'pullRequestReviewId'], line => ['updatePullRequestReviewComment', 'pullRequestReviewCommentId'], pull => ['updatePullRequest', 'pullRequestId'], issue => ['updateIssue', 'id'] }->{ $$ask{kind} } // die "unknown: $$ask{kind}\n" };
    mutate($$ask{host}, $name, { $id => $$ask{id}, map { defined $$ask{$_} ? ($_ => $$ask{$_}) : () } $$ask{kind} eq 'pull' ? qw(title body baseRefName maintainerCanModify) : $$ask{kind} eq 'issue' ? qw(title body) : 'body' }, 'clientMutationId');
  },
  delete => sub { my ($ask) = @_; mutate($$ask{host}, { comment => 'deleteIssueComment', line => 'deletePullRequestReviewComment' }->{ $$ask{kind} } // die("unknown: $$ask{kind}\n"), { id => $$ask{id} }, 'clientMutationId') },

  # レビュー。threads は、手元にためた行のコメント。見せていたコミットに付ける
  review => sub {
    my ($ask) = @_;
    my $event = one_of($$ask{event}, qw(COMMENT APPROVE REQUEST_CHANGES));
    still(@$ask{qw(host id oid)}) if $event ne 'COMMENT';
    my @threads = @{ $$ask{threads} // [] };
    # ファイル全体へのものは、レビューと一緒には送れないので、書きかけのレビューに足してから、まとめて出す
    my @whole = grep { !$$_{line} } @threads;
    my $input = { pullRequestId => $$ask{id}, commitOID => $$ask{oid}, ($$ask{body} // '') ne '' ? (body => $$ask{body}) : (), threads => [map { thread_of($_) } grep { $$_{line} } @threads] };
    return mutate($$ask{host}, 'addPullRequestReview', { %$input, event => $event }, 'clientMutationId') unless @whole;
    my $review = mutate($$ask{host}, 'addPullRequestReview', $input, 'pullRequestReview { id }')->{pullRequestReview}{id};
    my $sent = eval {
      mutate($$ask{host}, 'addPullRequestReviewThread', { pullRequestReviewId => $review, path => $$_{path}, body => $$_{body}, subjectType => 'FILE' }, 'clientMutationId') for @whole;
      mutate($$ask{host}, 'submitPullRequestReview', { pullRequestReviewId => $review, event => $event, ($$ask{body} // '') ne '' ? (body => $$ask{body}) : () }, 'clientMutationId');
    };
    if (!$sent) {
      my $why = $@;
      # 途中で止まったら、GitHub に書きかけを残さない（残すと、次のレビューが作れない）
      eval { mutate($$ask{host}, 'deletePullRequestReview', { pullRequestReviewId => $review }, 'clientMutationId') };
      die $why;
    }
    return $sent;
  },
  viewed => sub { my ($ask) = @_; mutate($$ask{host}, $$ask{on} ? 'markFileAsViewed' : 'unmarkFileAsViewed', { pullRequestId => $$ask{id}, path => $$ask{path} }, 'clientMutationId') },

  # マージ。見せたコミットと違えば、GitHub が断る（expectedHeadOid）
  merge => sub {
    my ($ask) = @_;
    my ($host, $id, $how) = @$ask{qw(host id how)};
    return mutate($host, 'disablePullRequestAutoMerge', { pullRequestId => $id }, 'clientMutationId') if $how eq 'auto-off';
    return mutate($host, 'dequeuePullRequest', { id => $id }, 'clientMutationId') if $how eq 'unqueue';
    my %same = (pullRequestId => $id, expectedHeadOid => $$ask{oid});
    return mutate($host, 'enqueuePullRequest', \%same, 'clientMutationId') if $how eq 'queue';
    my $input = { %same, mergeMethod => one_of($$ask{method}, qw(MERGE SQUASH REBASE)), defined $$ask{title} ? (commitHeadline => $$ask{title}) : (), defined $$ask{body} ? (commitBody => $$ask{body}) : () };
    return mutate($host, 'enablePullRequestAutoMerge', $input, 'clientMutationId') if $how eq 'auto';
    die "unknown: $how\n" unless $how eq 'now';
    mutate($host, 'mergePullRequest', $input, 'clientMutationId');
    # マージは済んでいるので、ブランチを消せなくても、失敗にはしない
    my $left = defined $$ask{ref} && !eval { drop_branch($ask) } ? reason($@) : undef;
    return { left => $left };
  },
  ready => sub { my ($ask) = @_; mutate($$ask{host}, $$ask{on} ? 'markPullRequestReadyForReview' : 'convertPullRequestToDraft', { pullRequestId => $$ask{id} }, 'clientMutationId') },
  close => sub { my ($ask) = @_; mutate($$ask{host}, $$ask{on} ? 'closePullRequest' : 'reopenPullRequest', { pullRequestId => $$ask{id} }, 'clientMutationId') },
  update => sub { my ($ask) = @_; mutate($$ask{host}, 'updatePullRequestBranch', { pullRequestId => $$ask{id}, expectedHeadOid => $$ask{oid}, updateMethod => 'MERGE' }, 'clientMutationId') },
  revert => sub { my ($ask) = @_; mutate($$ask{host}, 'revertPullRequest', { pullRequestId => $$ask{id} }, 'revertPullRequest { number url }')->{revertPullRequest} },
  'delete-branch' => \&drop_branch,

  # CI のやり直しと、初めての人の PR の実行の許可。runs は GitHub Actions の実行の番号
  rerun => sub {
    my ($ask) = @_;
    my $end = { failed => 'rerun-failed-jobs', all => 'rerun', approve => 'approve' }->{ $$ask{how} } // die "unknown: $$ask{how}\n";
    problem('gone') if grep { !/^\d+$/ } @{ $$ask{runs} };
    post($$ask{host}, 'repos/' . repo_name($$ask{repo}) . "/actions/runs/$_/$end") for @{ $$ask{runs} };
    return {};
  },

  # ラベル・担当・レビューを頼む人。足すものと外すものだけを送る（その間に、ほかの人が変えたものを消さない）
  set => sub {
    my ($ask) = @_;
    my ($host, $id) = @$ask{qw(host id)};
    my ($add, $drop) = map { $$ask{$_} // [] } qw(add drop);
    my $of = sub { my ($key, $team, @rows) = @_; return [map { $$_{$key} } grep { !$$_{team} == !$team } @rows] };
    if ($$ask{kind} eq 'reviewers') {
      mutate($host, 'requestReviews', { pullRequestId => $id, userIds => $of->('id', 0, @$add), teamIds => $of->('id', 1, @$add), union => JSON::PP::true }, 'clientMutationId') if @$add;
      # 取り消すのは、REST だけにある
      problem('gone') if $$ask{number} !~ /^\d+$/;
      api($host, ['--method', 'DELETE', 'repos/' . repo_name($$ask{repo}) . "/pulls/$$ask{number}/requested_reviewers", '--input', '-'], input => $JSON->encode({ reviewers => $of->('name', 0, @$drop), team_reviewers => $of->('name', 1, @$drop) }), limit => 60) if @$drop;
      return {};
    }
    my ($put, $take, $on, $key) = @{ { labels => [qw(addLabelsToLabelable removeLabelsFromLabelable labelableId labelIds)], assignees => [qw(addAssigneesToAssignable removeAssigneesFromAssignable assignableId assigneeIds)] }->{ $$ask{kind} } // die "unknown: $$ask{kind}\n" };
    mutate($host, $put, { $on => $id, $key => [map { $$_{id} } @$add] }, 'clientMutationId') if @$add;
    mutate($host, $take, { $on => $id, $key => [map { $$_{id} } @$drop] }, 'clientMutationId') if @$drop;
    return {};
  },

  # Issue を作る・閉じる・開き直す。of は、重複しているときの、元の Issue の番号
  issue => sub {
    my ($ask) = @_;
    return mutate($$ask{host}, 'createIssue', { repositoryId => $$ask{id}, title => $$ask{title}, body => $$ask{body}, labelIds => $$ask{labels} // [], assigneeIds => $$ask{assignees} // [] }, 'issue { number url }')->{issue};
  },
  'close-issue' => sub {
    my ($ask) = @_;
    my $input = { issueId => $$ask{id}, stateReason => one_of($$ask{reason}, qw(COMPLETED NOT_PLANNED DUPLICATE)) };
    if ($$ask{of}) {
      my ($owner, $name) = split /\//, $$ask{repo};
      my ($said) = graphql($$ask{host}, [\'query ($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { issue(number: $number) { id } } }'], { owner => $owner, name => $name, number => $$ask{of} + 0 });
      $$input{duplicateIssueId} = $JSON->decode($said)->{data}{repository}{issue}{id};
    }
    return mutate($$ask{host}, 'closeIssue', $input, 'clientMutationId');
  },
  'reopen-issue' => sub { my ($ask) = @_; mutate($$ask{host}, 'reopenIssue', { issueId => $$ask{id} }, 'clientMutationId') },

  # GitHub Projects のカードの、欄 1 つ。value が無ければ、空にする
  card => sub {
    my ($ask) = @_;
    my $on = { projectId => $$ask{project}, itemId => $$ask{id}, fieldId => $$ask{field} };
    return mutate($$ask{host}, 'clearProjectV2ItemFieldValue', $on, 'clientMutationId') unless $$ask{value};
    return mutate($$ask{host}, 'updateProjectV2ItemFieldValue', { %$on, value => $$ask{value} }, 'clientMutationId');
  },

  # 今いるブランチの PR を作る。まだ送っていないコミットがあれば、送ってから
  create => sub {
    my ($ask) = @_;
    my $here = here();
    # 見せた後に、ブランチやコミットが変わっていたら（エージェントが続きをコミットしたなど）、見せていないものは送らない
    my $oid = git('rev-parse', '-q', '--verify', 'HEAD') // '';
    problem('moved') if grep { $$here{$_} ne ($$ask{$_} // '') } qw(host repo head from to) or $oid ne $$ask{oid};
    my $own = lc $$here{from} eq lc $$here{repo};
    problem('same-branch') if $own && $$ask{head} eq $$ask{base};
    push_head($here, $oid);
    my ($owner, $name) = split /\//, $$here{from};
    my $input = { repositoryId => $$ask{id}, baseRefName => $$ask{base}, headRefName => $own ? $$ask{head} : "$owner:$$ask{head}", title => $$ask{title}, body => $$ask{body}, draft => flag($$ask{draft}) };
    # 同じ持ち主のフォークは、名前だけでは見分けられない
    if (!$own) {
      my ($said) = graphql($$here{host}, [\'query ($owner: String!, $name: String!) { repository(owner: $owner, name: $name) { id } }'], { owner => $owner, name => $name });
      $$input{headRepositoryId} = $JSON->decode($said)->{data}{repository}{id};
    }
    my $made = eval { mutate($$here{host}, 'createPullRequest', $input, 'pullRequest { number url }') } // problem('pushed', detail => reason($@));
    unlink map { "$DATA/kept/$_-" . draft_name($here) . '.json' } qw(draft handed);
    return $$made{pullRequest};
  },
);

run_main(sub {
  my $ask = $JSON->decode(encode_utf8($ARGV[0] // '{}'));
  my $act = $WRITING{ $$ask{act} // '' } or die "unknown: " . ($$ask{act} // '') . "\n";
  binmode STDOUT;
  # ほかの人が変えていたら、画像も送らずに、今の文を返す
  my $now = $$ask{act} eq 'edit' && defined $$ask{was} ? changed($ask) : undef;
  return print $JSON->encode({ now => $now }) if defined $now;
  $$_{body} = with_images($ask, $$_{body}) for grep { defined $$_{body} } $ask, @{ $$ask{threads} // [] };
  my $done = $act->($ask);
  # もう書き終えているので、片付けでつまずいても、失敗にはしない
  unlink @used;
  eval { forget($ask) };
  # 書く前の返事を、もう見せない
  unlink map { glob "\Q$DATA\E/cache/$_-*" } qw(side pull issue search merge);
  print $JSON->encode($done // {});
});
