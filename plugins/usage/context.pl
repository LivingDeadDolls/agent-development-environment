# 文脈の量: 開いているタスクのフォルダで、一番後に動いた会話が、返事のたびに読み込んでいるトークンの数。
# 会話の画面でもターミナルでも、同じ記録が残るので、どちらでも分かる。記録の終わりだけを読む
use strict;
use warnings;
use utf8;
use Cwd 'abs_path';
use Encode qw(decode_utf8 encode_utf8);
use File::Find 'find';

# 記録の終わりから読む大きさ（バイト）
my $TAIL = 1_000_000;

sub numbers_in { my %found; my ($text) = @_; $found{$1} //= $2 while $text =~ /"(\w+)":(\d+)/g; return \%found }

# 後ろの行から見て、使用量の書いてある行を読む。[トークンの数, 文脈の大きさ（分からなければ undef）]
my %LAST = (
  claude => sub {
    my ($line) = @_;
    my $at = rindex $line, '"usage":{';
    return if $at < 0 || index($line, '"role":"assistant"') < 0 || index($line, '"isSidechain":true') >= 0;
    my $n = numbers_in(substr $line, $at, 900);
    my $sum = 0;
    $sum += $$n{$_} // 0 for qw(input_tokens cache_read_input_tokens cache_creation_input_tokens output_tokens);
    return $sum ? [$sum, undef] : ();
  },
  codex => sub {
    my ($line) = @_;
    return if index($line, '"payload":{"type":"token_count"') < 0;
    my ($last) = $line =~ /"last_token_usage":(\{[^{}]*\})/ or return;
    my ($window) = $line =~ /"model_context_window":(\d+)/;
    return [numbers_in("$last")->{total_tokens} // 0, $window];
  },
);

sub last_used {
  my ($service, $path) = @_;
  open my $in, '<:raw', $path or return undef;
  my $size = -s $in;
  seek $in, $size > $TAIL ? $size - $TAIL : 0, 0;
  for my $line (reverse <$in>) {
    my ($found) = $LAST{$service}->($line);
    return $found if $found;
  }
  return undef;
}

# { service, tokens, window }。1 日のうちに動いた会話が無ければ undef
sub context_in {
  my ($folder) = @_;
  $folder = abs_path($folder) // return undef;
  my @found;
  my $add = sub {
    my ($service, $path) = @_;
    my $changed = (stat $path)[9] // return;
    push @found, [$changed, $service, $path] if time - $changed < 86_400;
  };
  my %wanted = map { $_ => 1 } services();
  if ($wanted{claude}) {
    # Claude Code は、フォルダのパスの英数字のほかを - にした名前のフォルダに置く
    my $slug = decode_utf8($folder) =~ s/[^A-Za-z0-9]/-/gr;
    for (folders_of('claude')) {
      my $home = encode_utf8(expand($_ eq '' ? '~/.claude' : $_));
      $add->('claude', $_) for glob_in("$home/projects/$slug");
    }
  }
  if ($wanted{codex}) {
    for (folders_of('codex')) {
      my $root = abs_path(encode_utf8(expand($_ eq '' ? '~/.codex' : $_)) . '/sessions') // next;
      find({ no_chdir => 1, wanted => sub { $add->('codex', $_) if /\.jsonl\z/ } }, $root) if -d $root;
    }
  }
  for (sort { $$b[0] <=> $$a[0] } @found) {
    my (undef, $service, $path) = @$_;
    next if $service eq 'codex' && !started_in($path, $folder);
    my $last = last_used($service, $path) or next;
    return { service => $service, tokens => $$last[0], window => $$last[1] };
  }
  return undef;
}

sub glob_in {
  my ($folder) = @_;
  opendir my $in, $folder or return;
  return map { "$folder/$_" } grep { /\.jsonl\z/ } readdir $in;
}

# Codex の記録は日付で分けてあり、動かしたフォルダは 1 行目に書いてある
sub started_in {
  my ($path, $folder) = @_;
  open my $in, '<:raw', $path or return 0;
  my $first = <$in> // return 0;
  my ($cwd) = $first =~ /"cwd":("(?:[^"\\]|\\.)*")/ or return 0;
  return encode_utf8(JSON::PP->new->utf8->allow_nonref->decode("$cwd")) eq $folder;
}

1;
