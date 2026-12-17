#!/usr/bin/env bash
# Imports a project as files: copies the tracked files of one source commit into projects/<name>/
# and commits them on the import spec's branch. The history stays in the source.
#
#   tools/import/import.sh --source <path-or-url> --commit <rev> --name <name>
#                          --visibility public|private [--history reachable|not-reachable]
#                          [--reviewed] [--rules <rule-file>]... [--draft-rules <dir>]
#
# Runs on the host, from the root of a checkout, after the import spec was approved. It never
# pushes. Contract: specs/005-import-procedure/contracts/import-cli.md. Why it works this way:
# specs/005-import-procedure/research.md. The rule file (replace strings, exclude entries), the
# exclusions that replaced 005's refusals and the record of differences:
# specs/007-import-replacement/contracts/import-cli.md and research.md. Several rule files, rule
# names "<file> line N" and the draft mode (--draft-rules, which writes rule files instead of
# importing): specs/008-import-rule-drafts/contracts/import-cli.md and research.md. Compatible
# with macOS bash 3.2 and BSD tools; perl is needed only for replace rules and the draft mode.
set -euo pipefail

PROG=import
# A TAB, for patterns inside double quotes: bash 3.2 does not expand $'\t' there
tab=$'\t'

usage() {
  cat >&2 <<'EOF'
usage: tools/import/import.sh --source <path-or-url> --commit <rev> --name <name>
                              --visibility public|private
                              [--history reachable|not-reachable] [--reviewed]
                              [--rules <rule-file>]... [--draft-rules <dir>]
EOF
  [ -z "${1:-}" ] || echo "$PROG: $1" >&2
  exit 2
}

# Refuses: before step 7 nothing in the target has changed; during it, the EXIT trap restores.
die() {
  echo "$PROG: $*" >&2
  exit 1
}

# --- Arguments -----------------------------------------------------------------------------------

source_loc=""
rev=""
name=""
visibility=""
history=""
reviewed=0
name_given=0
rules_given=0
rules_n=0
draft_dir=""
draft_given=0
while [ $# -gt 0 ]; do
  case "$1" in
    --source) [ $# -ge 2 ] || usage "--source needs a value"; source_loc=$2; shift 2 ;;
    --commit) [ $# -ge 2 ] || usage "--commit needs a value"; rev=$2; shift 2 ;;
    --name) [ $# -ge 2 ] || usage "--name needs a value"; name=$2; name_given=1; shift 2 ;;
    --visibility) [ $# -ge 2 ] || usage "--visibility needs a value"; visibility=$2; shift 2 ;;
    --history) [ $# -ge 2 ] || usage "--history needs a value"; history=$2; shift 2 ;;
    --reviewed) reviewed=1; shift ;;
    --rules)
      [ $# -ge 2 ] && [ -n "$2" ] || usage "--rules needs a value"
      rules_files[$rules_n]=$2
      rules_n=$((rules_n + 1))
      rules_given=1
      shift 2
      ;;
    --draft-rules) [ $# -ge 2 ] && [ -n "$2" ] || usage "--draft-rules needs a value"; draft_dir=$2; draft_given=1; shift 2 ;;
    -h | --help) usage ;;
    *) usage "unknown argument: $1" ;;
  esac
done

[ -n "$source_loc" ] && [ -n "$rev" ] && [ "$name_given" = 1 ] && [ -n "$visibility" ] \
  || usage "--source, --commit, --name and --visibility are required"

name_re='^[a-z0-9]+(-[a-z0-9]+)*$'
[[ $name =~ $name_re ]] || usage "invalid project name '$name': lowercase letters and digits in hyphen-separated words"

case "$visibility" in
  public) [ -n "$history" ] || history=reachable ;;
  private) [ -n "$history" ] || history=not-reachable ;;
  *) usage "--visibility must be public or private" ;;
esac
case "$history" in
  reachable | not-reachable) ;;
  *) usage "--history must be reachable or not-reachable" ;;
esac
[ "$visibility:$history" != "private:reachable" ] \
  || usage "a private source cannot be reachable to readers here: use --history not-reachable"
# The draft mode only writes drafts: there is no confirmation to skip
[ "$draft_given:$reviewed" != 1:1 ] || usage "--draft-rules and --reviewed cannot be used together"

# A URL has a scheme (https://, ssh://, file://) or is scp-like (host:path, no slash before the
# colon). Anything else is a bare path.
is_url() {
  case "$1" in
    [A-Za-z]*://*) return 0 ;;
    /* | ./* | ../*) return 1 ;;
    *:*) case "${1%%:*}" in */*) return 1 ;; *) return 0 ;; esac ;;
    *) return 1 ;;
  esac
}

# --- Step 1: the target --------------------------------------------------------------------------

top=$(git rev-parse --show-toplevel 2> /dev/null) || die "not inside a git checkout"
[ "$(cd "$top" && pwd -P)" = "$(pwd -P)" ] || die "run from the root of the checkout ($top)"

git diff --quiet && git diff --cached --quiet \
  || die "the checkout has uncommitted or staged changes to tracked files; commit or stash them first"

branch=$(git symbolic-ref --short -q HEAD || true)
branch_re="^feature/([0-9]{3})-${name}-import\$"
[[ $branch =~ $branch_re ]] \
  || die "run on the import spec's branch feature/NNN-$name-import (current: ${branch:-detached HEAD})"
spec_dir="specs/${BASH_REMATCH[1]}-$name-import"
[ -d "$spec_dir" ] || die "the import spec directory $spec_dir does not exist on this branch"

dest="projects/$name"
{ [ ! -e "$dest" ] && [ ! -L "$dest" ]; } || die "$dest already exists; re-importing is not part of this procedure"

[ -z "$(git tag -l "$name/*")" ] || die "tags starting with '$name/' already exist; choose another name"

if [ "$visibility" = public ] && ! is_url "$source_loc"; then
  die "a public source must be given as the URL readers should open (https://, ssh://, file:// or host:path), not a bare path"
fi

# The rule files (specs/007-import-replacement/contracts/import-cli.md, research.md R1): regular
# files outside the work tree, so that what they hide cannot be committed by accident. Several may
# be given, applied in the order given (specs/008-import-rule-drafts research.md R7). A rule is named
# "<file name> line <N>" in every message, never by content; two files with the same name are
# refused, so that the name is unambiguous. Replace rules go to rep_*, exclude rules to exc_*, each
# with its name in rep_line / exc_line.
rep_n=0
exc_n=0
top_real=$(cd "$top" && pwd -P)
rule_names=" "
f=0
while [ "$f" -lt "$rules_n" ]; do
  rules_file=${rules_files[$f]}
  f=$((f + 1))
  rname=$(basename "$rules_file")
  [ ! -L "$rules_file" ] || die "the rule file $rname is a symlink; give the file itself"
  [ -f "$rules_file" ] || die "the rule file $rname does not exist or is not a regular file"
  case "$rule_names" in
    *" $rname/ "*) die "two rule files are named $rname: rules are named by file name, so give files with different names" ;;
  esac
  rule_names="$rule_names$rname/ "
  rules_dir=$(cd "$(dirname "$rules_file")" && pwd -P) || die "cannot read the directory of the rule file $rname"
  case "$rules_dir/" in
    "$top_real/"*) die "the rule file $rname is inside the checkout ($top); keep it outside, where it cannot be committed" ;;
  esac
  lineno=0
  while IFS= read -r line || [ -n "$line" ]; do
    lineno=$((lineno + 1))
    at="$rname line $lineno"
    case "$line" in
      '' | '#'*) continue ;;
    esac
    stripped=${line#"${line%%[![:space:]]*}"}
    case "$stripped" in '' | '#'*) continue ;; esac
    kind=${line%%"$tab"*}
    rest=${line#*"$tab"}
    [ "$kind" != "$line" ] || die "$at: expected 'replace<TAB>string<TAB>value' or 'exclude<TAB>path'"
    case "$kind" in
      replace)
        case "$rest" in *"$tab"*) ;; *) die "$at: a replace rule has three fields: replace<TAB>string<TAB>value" ;; esac
        str=${rest%%"$tab"*}
        val=${rest#*"$tab"}
        case "$val" in *"$tab"*) die "$at: a replace rule has three fields: replace<TAB>string<TAB>value" ;; esac
        [ "$(printf '%s' "$str" | wc -c | tr -d ' ')" -ge 3 ] \
          || die "$at: the string must be at least 3 bytes long"
        case "$val" in *"$str"*) die "$at: the value contains the string it replaces" ;; esac
        rep_line[$rep_n]=$at
        rep_str[$rep_n]=$str
        rep_val[$rep_n]=$val
        rep_hits[$rep_n]=0
        rep_n=$((rep_n + 1))
        ;;
      exclude)
        case "$rest" in '' | *"$tab"*) die "$at: an exclude rule has two fields: exclude<TAB>path" ;; esac
        exc_line[$exc_n]=$at
        exc_path[$exc_n]=$rest
        exc_hit[$exc_n]=0
        exc_n=$((exc_n + 1))
        ;;
      *) die "$at: expected 'replace<TAB>string<TAB>value' or 'exclude<TAB>path'" ;;
    esac
  done < "$rules_file"
done
# A public source is recorded by its URL: a string hidden in the copy must not be in it
i=0
while [ "$visibility" = public ] && [ "$i" -lt "$rep_n" ]; do
  case "$source_loc" in
    *"${rep_str[$i]}"*) die "${rep_line[$i]}: its string is in the source URL, which the record and the commit message name" ;;
  esac
  i=$((i + 1))
done

# The draft directory (specs/008-import-rule-drafts research.md R9): outside the checkout, not a
# symlink, without earlier drafts. It is created only when there is something to write; files and
# directories made in draft mode are readable by their owner only.
if [ "$draft_given" = 1 ]; then
  [ ! -L "$draft_dir" ] || die "the draft directory $draft_dir is a symlink; give a directory itself"
  if [ -e "$draft_dir" ]; then
    [ -d "$draft_dir" ] || die "the draft directory $draft_dir is not a directory"
    draft_real=$(cd "$draft_dir" && pwd -P)
  else
    draft_real=$(cd "$(dirname "$draft_dir")" 2> /dev/null && pwd -P) \
      || die "the parent directory of the draft directory $draft_dir does not exist"
    draft_real=$draft_real/$(basename "$draft_dir")
  fi
  case "$draft_real/" in
    "$top_real/"*) die "the draft directory $draft_dir is inside the checkout ($top); keep it outside, where it cannot be committed" ;;
  esac
  for held in "$draft_dir"/secrets*.tsv "$draft_dir"/rules*.tsv; do
    { [ ! -e "$held" ] && [ ! -L "$held" ]; } \
      || die "the draft directory $draft_dir already holds draft rule files; give a new directory"
  done
  umask 077
fi

# --- Step 2: tools -------------------------------------------------------------------------------

pin=$(sed -n 's/^gitleaks *= *"\([^"]*\)".*/\1/p' .mise.toml 2> /dev/null || true)
[ -n "$pin" ] || die "no gitleaks pin found in .mise.toml"
command -v gitleaks > /dev/null 2>&1 || die "gitleaks not found; run 'mise install' (version $pin)"
have=$(gitleaks version 2> /dev/null | head -1 || true)
have=${have#v}
[ "$have" = "$pin" ] || die "gitleaks $have found, but .mise.toml pins $pin; run 'mise install'"
# perl replaces the strings in file contents, byte for byte (specs/007-import-replacement R4)
[ "$rep_n" = 0 ] || command -v perl > /dev/null 2>&1 || die "perl not found; it is needed for replace rules"
# The draft mode reads gitleaks' report with perl's core JSON::PP (specs/008-import-rule-drafts R2)
[ "$draft_given" = 0 ] || perl -MJSON::PP -e 1 > /dev/null 2>&1 \
  || die "perl with its core module JSON::PP not found; it is needed for the draft mode"

# --- Temporary directory and the restore on failure ----------------------------------------------

# macOS sets TMPDIR with a trailing "/": without it, $tmp has no "//", which gitleaks would clean
# away in the paths it reports (findings_of below)
tmp_base=${TMPDIR:-/tmp}
tmp_base=${tmp_base%/}
tmp=$(mktemp -d "${tmp_base:-/tmp}/import.XXXXXX")
stage="$tmp/stage"
: > "$tmp/diff-replaced"
: > "$tmp/diff-renamed"
: > "$tmp/diff-excluded"
writing=0
committed=0

restore_target() {
  rm -rf -- "$dest"
  git reset -q -- . > /dev/null 2>&1 || true
  local f
  for f in .bazelignore README.md; do
    if git cat-file -e "HEAD:$f" 2> /dev/null; then
      git checkout -q HEAD -- "$f" 2> /dev/null || true
    else
      rm -f -- "$f"
    fi
  done
}

on_exit() {
  local code=$?
  if [ "$writing" = 1 ] && [ "$committed" = 0 ]; then
    restore_target
    echo "$PROG: failed while writing; the checkout was restored" >&2
  fi
  rm -rf -- "$tmp"
  exit "$code"
}
trap on_exit EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# --- Step 3: the source --------------------------------------------------------------------------

echo "$PROG: cloning the source" >&2
git clone --bare --quiet -- "$source_loc" "$tmp/src.git" || die "cannot clone the source"
src_git() { git --git-dir="$tmp/src.git" "$@"; }
commit=$(src_git rev-parse --verify --quiet "$rev^{commit}" 2> /dev/null) \
  || die "commit '$rev' not found in the source"

# --- Steps 4 and 5: the tree, refusals, staging --------------------------------------------------

# Succeeds if a symlink at $1 (relative to the project) with target $2 would point outside the
# project directory. Lexical: nothing is resolved on disk.
link_escapes() {
  local link=$1 target=$2 dir depth part
  case "$target" in /*) return 0 ;; esac
  dir=$(dirname "$link")
  depth=0
  if [ "$dir" != . ]; then
    depth=$(printf '%s\n' "$dir" | tr '/' '\n' | grep -c .)
  fi
  local IFS=/ escapes=1
  set -f # split on / without expanding * or ? in a path component
  for part in $target; do
    case "$part" in
      '' | .) ;;
      ..) depth=$((depth - 1)); [ "$depth" -ge 0 ] || { escapes=0; break; } ;;
      *) depth=$((depth + 1)) ;;
    esac
  done
  set +f
  return "$escapes"
}

if [ "$rules_given" = 1 ]; then
  echo "$PROG: applying $((rep_n + exc_n)) rule(s)" >&2
  i=0
  while [ "$i" -lt "$rep_n" ]; do
    case "$name" in
      *"${rep_str[$i]}"*) echo "warning: ${rep_line[$i]} matches the project name, which appears throughout the copy and the record" >&2 ;;
    esac
    i=$((i + 1))
  done
fi

lfs_prefix='version https://git-lfs.github.com/spec/'

# A path is a valid relative path: not empty, no empty, "." or ".." component, no leading "/"
valid_path() {
  case "/$1/" in //* | *//* | */./* | */../*) return 1 ;; esac
}

# rewrite TEXT [path]: sets rw to TEXT with the replace rules applied in file order, rw_n to the
# number of rules that changed it, and counts each rule's hits. With "path", rw_bad is set to the
# number of the first rule after which rw is not a valid relative path. The string is matched
# literally (quoted in the pattern: research.md R4) and the text is rebuilt from the parts around
# each occurrence: the replacement part of ${var//pat/rep} treats quotes, "&" and backslashes
# differently across bash versions.
rewrite() {
  local k=0 s v out
  rw=$1
  rw_n=0
  rw_bad=""
  while [ "$k" -lt "$rep_n" ]; do
    case "$rw" in
      *"${rep_str[$k]}"*)
        s=${rep_str[$k]}
        v=${rep_val[$k]}
        out=""
        while :; do
          case "$rw" in *"$s"*) ;; *) break ;; esac
          out=$out${rw%%"$s"*}$v
          rw=${rw#*"$s"}
        done
        rw=$out$rw
        rep_hits[$k]=$((rep_hits[$k] + 1))
        rw_n=$((rw_n + 1))
        if [ "${2:-}" = path ] && [ -z "$rw_bad" ] && ! valid_path "$rw"; then rw_bad=${rep_line[$k]}; fi
        ;;
    esac
    k=$((k + 1))
  done
}

# Each entry of the commit is copied or left out (specs/007-import-replacement research.md R2).
# Per entry i: e_src (path in the commit), e_mode, e_oid, e_new (path with the rules applied),
# e_tgt (symlink target, rules applied), e_rep (replacements in the content or target),
# e_why (why it is left out; empty when copied), e_name (its name in the copy or, when left out,
# in the record).
mkdir -p "$tmp/blobs"
: > "$tmp/text-list"
n_e=0
while IFS= read -r -d '' entry; do
  mode=${entry%% *}
  rest=${entry#* }
  rest=${rest#* }
  oid=${rest%%$'\t'*}
  path=${rest#*$'\t'}
  rewrite "$path" path
  case "$path" in
    *$'\n'*)
      # Shown with the rules applied and each newline as \n (awk: portable, unlike a backslash in
      # bash's pattern substitution); the trailing "." keeps a final newline through $( )
      shown=$(printf '%s.' "$rw" | awk 'NR > 1 { printf "\\n" } { printf "%s", $0 }')
      die "a path in commit $commit contains a newline, which the record cannot hold: ${shown%.}"
      ;;
  esac
  [ -z "$rw_bad" ] || die "$rw_bad: a rewritten path is not a valid relative path (empty, '.' or '..' component, or leading '/')"
  new=$rw
  e_rep[$n_e]=0
  e_byrule[$n_e]=0
  why=""
  target=""
  j=0
  while [ "$j" -lt "$exc_n" ]; do
    if [ "${exc_path[$j]}" = "$path" ]; then
      why="excluded by ${exc_line[$j]}"
      e_byrule[$n_e]=1
      exc_hit[$j]=1
      break
    fi
    j=$((j + 1))
  done
  case "$mode" in
    160000) [ -n "$why" ] || why="submodule" ;;
    120000)
      target=$(src_git cat-file blob "$oid")
      if [ -z "$why" ]; then
        if link_escapes "$path" "$target"; then
          why="symlink pointing outside the project"
        else
          rewrite "$target"
          e_rep[$n_e]=$rw_n
          target=$rw
          ! link_escapes "$new" "$target" || why="symlink pointing outside the project"
        fi
      fi
      ;;
    100644 | 100755 | 100664)
      if [ -z "$why" ] && [ "$(src_git cat-file -s "$oid")" -le 1024 ] \
        && [ "$(src_git cat-file blob "$oid" | head -c ${#lfs_prefix})" = "$lfs_prefix" ]; then
        why="Git LFS pointer"
      fi
      [ -n "$why" ] || [ "$path" != ORIGIN ] || why="top-level ORIGIN, which the origin record would overwrite"
      if [ -z "$why" ]; then
        src_git cat-file blob "$oid" > "$tmp/blobs/$n_e"
        printf '%s\0' "$n_e" >> "$tmp/text-list"
      fi
      ;;
    *) [ -n "$why" ] || die "unexpected tree entry mode $mode for $path" ;;
  esac
  e_src[$n_e]=$path
  e_mode[$n_e]=$mode
  e_oid[$n_e]=$oid
  e_new[$n_e]=$new
  e_tgt[$n_e]=$target
  e_why[$n_e]=$why
  e_name[$n_e]=""
  n_e=$((n_e + 1))
done < <(src_git ls-tree -r -z --full-tree "$commit")

# Every exclude rule names an entry of the commit that is not a directory
j=0
while [ "$j" -lt "$exc_n" ]; do
  if [ "${exc_hit[$j]}" = 0 ]; then
    i=0
    while [ "$i" -lt "$n_e" ]; do
      case "${e_src[$i]}" in
        "${exc_path[$j]}/"*) die "${exc_line[$j]}: the exclude path is a directory of commit $commit; name the entries in it" ;;
      esac
      i=$((i + 1))
    done
    die "${exc_line[$j]}: the exclude path is not an entry of commit $commit"
  fi
  j=$((j + 1))
done

# Replace rules in file contents (research.md R3, R4): perl, bytes, fixed strings, the rules in
# file order, over the blobs of the files to copy. The strings are read from files, never from the
# command line. For each file perl prints one NUL-terminated record "kind<TAB>number<TAB>entry":
#   C count     the file was rewritten with count replacements
#   R rule      after all rules, rule number <rule>'s string is still in the file
#   B rule      a binary file holding rule number <rule>'s string: it is left out
# and at the end "H<TAB>rule<TAB>count" with the occurrences of each rule, binary files included.
remains=""
if [ "$rep_n" -gt 0 ]; then
  mkdir -p "$tmp/rules"
  i=0
  while [ "$i" -lt "$rep_n" ]; do
    printf '%s' "${rep_str[$i]}" > "$tmp/rules/$((i + 1)).s"
    printf '%s' "${rep_val[$i]}" > "$tmp/rules/$((i + 1)).v"
    i=$((i + 1))
  done
  cat > "$tmp/replace.pl" <<'PERL'
use strict;
use warnings;
my ($rules, $n, $base, $list) = @ARGV;
sub slurp {
  my ($f) = @_;
  open(my $h, '<:raw', $f) or die "cannot read $f: $!\n";
  local $/;
  my $c = <$h>;
  close $h;
  return defined $c ? $c : '';
}
my (@s, @v, @hits);
for my $i (1 .. $n) { push @s, slurp("$rules/$i.s"); push @v, slurp("$rules/$i.v"); push @hits, 0; }
binmode STDOUT, ':raw';
open(my $l, '<:raw', $list) or die "cannot read $list: $!\n";
local $/ = "\0";
FILE: while (my $id = <$l>) {
  chomp $id;
  my $c = slurp("$base/$id");
  if (index(substr($c, 0, 8000), "\0") >= 0) {
    my $first = 0;
    for my $i (0 .. $n - 1) {
      if (index($c, $s[$i]) >= 0) { $hits[$i]++; $first ||= $i + 1; }
    }
    print "B\t$first\t$id\0" if $first;
    next FILE;
  }
  my $total = 0;
  for my $i (0 .. $n - 1) {
    my $k = () = $c =~ /\Q$s[$i]\E/g;
    next unless $k;
    $hits[$i] += $k;
    $total += $k;
    $c =~ s/\Q$s[$i]\E/$v[$i]/g;
  }
  next FILE unless $total;
  for my $i (0 .. $n - 1) {
    if (index($c, $s[$i]) >= 0) { print "R\t" . ($i + 1) . "\t$id\0"; next FILE; }
  }
  open(my $o, '>:raw', "$base/$id") or die "cannot write $id: $!\n";
  print $o $c;
  close $o or die "cannot write $id: $!\n";
  print "C\t$total\t$id\0";
}
print "H\t" . ($_ + 1) . "\t$hits[$_]\0" for 0 .. $n - 1;
PERL
  perl "$tmp/replace.pl" "$tmp/rules" "$rep_n" "$tmp/blobs" "$tmp/text-list" > "$tmp/replaced.out" \
    || die "replacing the strings failed; nothing was imported"
  while IFS= read -r -d '' rec; do
    kind=${rec%%$'\t'*}
    rec=${rec#*$'\t'}
    num=${rec%%$'\t'*}
    id=${rec#*$'\t'}
    case "$kind" in
      C) e_rep[$id]=$num ;;
      R) remains="$remains  ${rep_line[$((num - 1))]}: in the content of ${e_new[$id]}"$'\n' ;;
      B) e_why[$id]="binary, matches ${rep_line[$((num - 1))]}" ;;
      H) rep_hits[$((num - 1))]=$((rep_hits[$((num - 1))] + id)) ;;
    esac
  done < "$tmp/replaced.out"
  # A rule whose string occurs only in entries that exclude rules leave out is not refused: an
  # exclusion accepted later must not require editing the rule (specs/008-import-rule-drafts R8).
  # Paths were counted above for every entry; here, the contents and symlink targets left out.
  in_left_out() { # RULE-NUMBER
    local i=0
    while [ "$i" -lt "$n_e" ]; do
      if [ "${e_byrule[$i]}" = 1 ]; then
        case "${e_mode[$i]}" in
          100644 | 100755 | 100664 | 120000)
            src_git cat-file blob "${e_oid[$i]}" > "$tmp/left-out-blob"
            ! grep -qaF -f "$tmp/rules/$1.s" "$tmp/left-out-blob" || return 0
            ;;
        esac
      fi
      i=$((i + 1))
    done
    return 1
  }
  i=0
  while [ "$i" -lt "$rep_n" ]; do
    [ "${rep_hits[$i]}" -gt 0 ] || in_left_out "$((i + 1))" || die "${rep_line[$i]} matches nothing in commit $commit"
    i=$((i + 1))
  done
fi

# Names (research.md R2, "Taken names"). The copied entries under their unchanged path claim it,
# and so does ORIGIN; then each rewritten path, then each left-out entry's recorded path, in the
# commit's order, takes the lowest free suffix ~N (N >= 2) before the extension when its own is
# taken. No name is derived from a replaced string.
add_suffix() { # PATH N: x/example.png 2 -> x/example~2.png; .env -> .env~2; a.tar.gz -> a.tar~2.gz
  local dir="" base=$1 lead stem ext=""
  case "$1" in */*) dir=${1%/*}/; base=${1##*/} ;; esac
  stem=${base#.}
  lead=${base%"$stem"}
  case "$stem" in *.*) ext=.${stem##*.}; stem=${stem%.*} ;; esac
  printf '%s' "$dir$lead$stem~$2$ext"
}
# Succeeds if PATH is a claimed file name or a directory of the copy
claimed_file_or_dir() {
  P=$1 awk 'BEGIN { p = ENVIRON["P"]; d = p "/"; l = length(d) }
    $0 == p || substr($0, 1, l) == d { f = 1; exit } END { exit !f }' "$tmp/claimed"
}
taken() { # copied|excluded PATH
  claimed_file_or_dir "$2" && return 0
  [ "$1" = excluded ] && grep -qxF -- "$2" "$tmp/claimed-excluded"
}
free_name() { # copied|excluded PATH: prints the name PATH gets
  local kind=$1 p=$2 prefix rest conflict n
  while :; do
    # A copied file cannot go under a name that is a copied file: suffix that component
    conflict=""
    if [ "$kind" = copied ]; then
      prefix=""
      rest=$p
      while :; do
        case "$rest" in */*) ;; *) break ;; esac
        prefix=${prefix:+$prefix/}${rest%%/*}
        rest=${rest#*/}
        if grep -qxF -- "$prefix" "$tmp/claimed"; then conflict=$prefix; break; fi
      done
    fi
    if [ -n "$conflict" ]; then
      n=2
      while grep -qxF -- "$(add_suffix "$conflict" "$n")" "$tmp/claimed"; do n=$((n + 1)); done
      p=$(add_suffix "$conflict" "$n")${p#"$conflict"}
      continue
    fi
    if taken "$kind" "$p"; then
      n=2
      while taken "$kind" "$(add_suffix "$p" "$n")"; do n=$((n + 1)); done
      p=$(add_suffix "$p" "$n")
    fi
    printf '%s' "$p"
    return
  done
}
echo ORIGIN > "$tmp/claimed"
: > "$tmp/claimed-excluded"
i=0
while [ "$i" -lt "$n_e" ]; do
  if [ -z "${e_why[$i]}" ] && [ "${e_new[$i]}" = "${e_src[$i]}" ]; then
    e_name[$i]=${e_src[$i]}
    printf '%s\n' "${e_src[$i]}" >> "$tmp/claimed"
  fi
  i=$((i + 1))
done
i=0
while [ "$i" -lt "$n_e" ]; do
  if [ -z "${e_why[$i]}" ] && [ "${e_new[$i]}" != "${e_src[$i]}" ]; then
    e_name[$i]=$(free_name copied "${e_new[$i]}")
    printf '%s\n' "${e_name[$i]}" >> "$tmp/claimed"
  fi
  i=$((i + 1))
done
i=0
while [ "$i" -lt "$n_e" ]; do
  if [ -n "${e_why[$i]}" ]; then
    e_name[$i]=$(free_name excluded "${e_new[$i]}")
    printf '%s\n' "${e_name[$i]}" >> "$tmp/claimed-excluded"
  fi
  i=$((i + 1))
done

# No rule's string is left in a name or a link target (contents: above)
i=0
while [ "$i" -lt "$n_e" ]; do
  k=0
  while [ "$k" -lt "$rep_n" ]; do
    case "${e_name[$i]}" in
      *"${rep_str[$k]}"*) remains="$remains  ${rep_line[$k]}: in a path"$'\n' ;;
    esac
    if [ -z "${e_why[$i]}" ]; then
      case "${e_tgt[$i]}" in
        *"${rep_str[$k]}"*) remains="$remains  ${rep_line[$k]}: in the target of the symlink ${e_name[$i]}"$'\n' ;;
      esac
    fi
    k=$((k + 1))
  done
  i=$((i + 1))
done
[ -z "$remains" ] || die "a rule's string remains in the copy after all rules; nothing was imported:"$'\n'"$remains"

# Records a marker for a path of the copy, shown in the review list: mark PATH TEXT
mark() { printf '%s\t%s\n' "$2" "$1" >> "$tmp/marks"; }
: > "$tmp/marks"

# Staging: the copied entries under their names; the lists of differences
mkdir -p "$stage"
: > "$tmp/files"
i=0
while [ "$i" -lt "$n_e" ]; do
  path=${e_name[$i]}
  if [ -n "${e_why[$i]}" ]; then
    printf '%s\n' "$path" >> "$tmp/diff-excluded"
    i=$((i + 1))
    continue
  fi
  mkdir -p "$stage/$(dirname "$path")"
  case "${e_mode[$i]}" in
    120000) ln -s "${e_tgt[$i]}" "$stage/$path" ;;
    *)
      cat "$tmp/blobs/$i" > "$stage/$path"
      [ "${e_mode[$i]}" != 100755 ] || chmod +x "$stage/$path"
      ;;
  esac
  printf '%s\n' "$path" >> "$tmp/files"
  if [ "${e_rep[$i]}" -gt 0 ]; then
    mark "$path" "replaced ${e_rep[$i]}"
    printf '%s\n' "$path" >> "$tmp/diff-replaced"
  fi
  if [ "${e_new[$i]}" != "${e_src[$i]}" ]; then
    mark "$path" renamed
    printf '%s\n' "$path" >> "$tmp/diff-renamed"
  fi
  i=$((i + 1))
done
[ -s "$tmp/files" ] || die "no file is left to copy from commit $commit; nothing was imported"

# A path of the commit as the summary shows it: its name in the copy or the record
shown_path() {
  local i=0
  while [ "$i" -lt "$n_e" ]; do
    if [ "${e_src[$i]}" = "$1" ]; then printf '%s' "${e_name[$i]}"; return; fi
    i=$((i + 1))
  done
  printf '%s' "$1"
}

# The differences from the source commit, for the summary, the record and the message
n_replaced=$(LC_ALL=C sort -u "$tmp/diff-replaced" | grep -c . || true)
n_renamed=$(LC_ALL=C sort -u "$tmp/diff-renamed" | grep -c . || true)
n_excluded=$(LC_ALL=C sort -u "$tmp/diff-excluded" | grep -c . || true)
differs=0
[ "$n_replaced$n_renamed$n_excluded" = 000 ] || differs=1

# What the record and the commit say (contracts/origin-record.md)
if [ "$visibility" = private ]; then
  recorded="not recorded: private source"
else
  recorded=$source_loc
fi
if [ "$history" = reachable ]; then
  history_sentence="The project's earlier history is in the source repository."
else
  history_sentence="The project's earlier history is not readable here."
fi

# For a private source: the strings that would reveal it (contracts/origin-record.md, FR-008a).
# They must not reach the record or the commit message, and copied files that contain them are
# marked names-source for review. The repository name is left out when it equals the project name,
# which the directory already shows. Strings shorter than 3 characters are left out as noise.
names_source_files=""
host=""
owner=""
path_part=""
repo_name=""
if [ "$visibility" = private ]; then
  : > "$tmp/tokens"
  add_token() {
    [ "${#1}" -ge 3 ] || return 0
    [ "$1" != "$name" ] || return 0
    printf '%s\n' "$1" >> "$tmp/tokens"
  }
  add_token "$source_loc"
  loc=${source_loc%/}
  repo_name=$(basename "$loc")
  add_token "${repo_name%.git}"
  if is_url "$source_loc"; then
    rest=${loc#*://}
    rest=${rest#*@}                 # user@
    host=${rest%%[/:]*}
    path_part=${rest#"$host"}
    path_part=${path_part#[/:]}
    owner=${path_part%%/*}
    add_token "$host"
    [ "$owner" = "$path_part" ] || add_token "$owner"
  fi
  names_source_files="$tmp/names-source"
  (cd "$stage" && grep -rIlwF -f "$tmp/tokens" . 2> /dev/null | sed 's|^\./||' | sort) > "$names_source_files" || true
fi

# --- Step 6: scan and review ---------------------------------------------------------------------

# The scan: the pinned gitleaks over a directory. The source's own .gitleaks.toml,
# .gitleaksignore and gitleaks:allow comments are not honoured: they were written for the source,
# not for what is published here (research.md R2). Sets scan to gitleaks' exit status.
printf '# Only gitleaks defaults: a .gitleaks.toml copied from the source is not read.\n[extend]\nuseDefault = true\n' > "$tmp/gitleaks.toml"
mkdir -p "$tmp/no-ignore"
# With "unredacted" (draft mode only), the report keeps the found values for the secret file: it
# stays in $tmp, which only its owner can read, and is never printed (specs/008-import-rule-drafts
# research.md R2).
run_gitleaks() { # DIR REPORT [unredacted]
  local redact=--redact
  [ "${3:-}" != unredacted ] || redact=""
  set +e
  gitleaks dir --no-banner --log-level error \
    --config "$tmp/gitleaks.toml" --gitleaks-ignore-path "$tmp/no-ignore" --ignore-gitleaks-allow \
    --max-archive-depth 8 $redact --report-format json --report-path "$2" \
    --exit-code 1 "$1" >&2
  scan=$?
  set -e
}
# The report is gitleaks' JSON: one object per finding, one "Key": value per line. Prints
# path<TAB>line rule for each, the path relative to DIR; the secret and the match never. DIR is
# under $tmp, whose name is unique: the path is cut after "/<name of $tmp>/<rest of DIR>/", so that
# it does not matter how gitleaks spells the part before (/private/var on macOS, "//" cleaned).
findings_of() { # REPORT DIR
  awk -v dir="/$(basename "$tmp")${2#"$tmp"}/" '
    /"RuleID":/ { v = $0; sub(/^[^:]*: *"/, "", v); sub(/",? *$/, "", v); rule = v }
    /"StartLine":/ { v = $0; sub(/^[^:]*: */, "", v); sub(/,? *$/, "", v); line = v }
    /"File":/ {
      v = $0; sub(/^[^:]*: *"/, "", v); sub(/",? *$/, "", v)
      i = index(v, dir)
      if (i > 0) v = substr(v, i + length(dir))
      print v "\t" line " " rule
    }' "$1" 2> /dev/null || true
}

# When the copy differs, the unchanged copy (every regular file of the commit at its source path,
# left-out files included) is scanned first, only to list the findings the rules removed
# (specs/007-import-replacement research.md R3 step 4, R7). Its paths are shown as published.
prescan=""
if [ "$differs" = 1 ]; then
  mkdir -p "$tmp/unchanged"
  while IFS= read -r -d '' entry; do
    mode=${entry%% *}
    rest=${entry#* }
    rest=${rest#* }
    oid=${rest%%$'\t'*}
    path=${rest#*$'\t'}
    case "$mode" in
      100644 | 100755 | 100664)
        mkdir -p "$tmp/unchanged/$(dirname "$path")"
        src_git cat-file blob "$oid" > "$tmp/unchanged/$path"
        ;;
    esac
  done < <(src_git ls-tree -r -z --full-tree "$commit")
  echo "$PROG: scanning the unchanged copy with gitleaks $pin" >&2
  run_gitleaks "$tmp/unchanged" "$tmp/unchanged-report.json"
  if [ "$scan" -ne 0 ]; then
    while IFS= read -r f; do
      [ -n "$f" ] || continue
      prescan="$prescan  $(shown_path "${f%"$tab"*}"):${f##*"$tab"}"$'\n'
    done <<< "$(findings_of "$tmp/unchanged-report.json" "$tmp/unchanged")"
  fi
fi

echo "$PROG: scanning $(wc -l < "$tmp/files" | tr -d ' ') files with gitleaks $pin" >&2
findings=""
if [ "$draft_given" = 1 ]; then
  run_gitleaks "$stage" "$tmp/report.json" unredacted
else
  run_gitleaks "$stage" "$tmp/report.json"
fi
if [ "$scan" -ne 0 ]; then
  findings=$(findings_of "$tmp/report.json" "$stage" | while IFS= read -r f; do
    printf '  %s:%s\n' "${f%"$tab"*}" "${f##*"$tab"}"
  done)
  [ -n "$findings" ] || die "gitleaks failed (exit $scan) without a report; nothing was imported"
  # The draft mode goes on: it drafts rules for the findings (specs/008-import-rule-drafts R1)
  [ "$draft_given" = 1 ] \
    || die "gitleaks found possible secrets; nothing was imported:"$'\n'"$findings"$'\n'"Draft rules with --draft-rules <dir>, or replace or exclude them with --rules."
fi

# The markers a file's name gives (" credentials?", " personal-data?"); the draft mode excludes
# such files (specs/008-import-rule-drafts research.md R6)
name_markers() {
  local lower
  lower=$(basename "$1" | tr 'A-Z' 'a-z')
  case "$lower" in
    .env | .env.* | *.pem | *.key | *.p12 | *.pfx | *.jks | *.keystore | id_rsa* | id_ed25519* \
      | *credential* | *secret* | .npmrc | .pypirc | .netrc | *.kdbx) printf ' credentials?' ;;
  esac
  case "$lower" in
    *.sql | *.sqlite | *.db | *.csv | *.mbox | *.eml | *.vcf | *.har) printf ' personal-data?' ;;
  esac
}

# The review: every file with its size and the markers of contracts/import-cli.md.
markers_of() {
  local path=$1 file="$stage/$1" size m=""
  if [ "$rules_given" = 1 ]; then
    m=$(P=$path awk 'BEGIN { p = ENVIRON["P"] }
      { i = index($0, "\t"); if (substr($0, i + 1) == p) printf " %s", substr($0, 1, i - 1) }' "$tmp/marks")
  fi
  if [ -L "$file" ]; then
    size=$(printf '%s' "$(readlink "$file")" | wc -c | tr -d ' ')
  else
    size=$(wc -c < "$file" | tr -d ' ')
    if [ "$(head -c 8000 "$file" | wc -c)" -ne "$(head -c 8000 "$file" | tr -d '\000' | wc -c)" ]; then
      m="$m binary"
    fi
    [ "$size" -le 1048576 ] || m="$m large"
  fi
  m="$m$(name_markers "$path")"
  case "/$path" in
    */.github/* | */.gitlab-ci.yml | */.circleci/* | */.travis.yml | */Jenkinsfile \
      | */azure-pipelines.yml | */renovate.json* | */.pre-commit-config.yaml | */.gitleaks.toml \
      | */.gitleaksignore) m="$m inert-here" ;;
  esac
  case "/$path" in
    */AGENTS.md | */CLAUDE.md | */GEMINI.md | */.claude/* | */.codex/* | */.cursor/* | */.specify/* \
      | */.github/copilot-instructions.md) m="$m agent-instructions" ;;
  esac
  if [ -n "${names_source_files:-}" ] && grep -qxF -- "$path" "$names_source_files"; then
    m="$m names-source"
  fi
  if [ -n "$m" ]; then
    printf '%10s  %s  [%s]\n' "$size" "$path" "${m# }"
  else
    printf '%10s  %s\n' "$size" "$path"
  fi
}

{
  echo
  echo "Files to copy into $dest/ (size in bytes, markers in brackets):"
  sort "$tmp/files" | while IFS= read -r path; do markers_of "$path"; done
  if [ -s "$tmp/diff-excluded" ]; then
    echo
    echo "Left out (not copied):"
    i=0
    while [ "$i" -lt "$n_e" ]; do
      [ -z "${e_why[$i]}" ] || printf '  %s  (%s)\n' "${e_name[$i]}" "${e_why[$i]}"
      i=$((i + 1))
    done
  fi
  if [ -n "$prescan" ]; then
    echo
    echo "Scan findings in the unchanged copy, removed by the rules:"
    printf '%s' "$prescan"
  fi
  if [ -n "$findings" ]; then
    echo
    echo "Scan findings in the copy (drafted below):"
    printf '%s\n' "$findings"
  fi
  echo
  ls "$stage" | grep -qiE '^readme' \
    || echo "warning: no README at the top level (constitution III expects one)"
  ls "$stage" | grep -qiE '^(licen[cs]e|copying)' \
    || echo "warning: no LICENSE at the top level; until one is added, the root MIT licence applies to these files"
  echo
  echo "Source: $recorded"
  echo "Commit: $commit"
  echo "History: $history_sentence"
  [ "$differs" = 0 ] \
    || echo "Differences from the source commit: $n_replaced replaced, $n_renamed renamed, $n_excluded excluded; listed in ORIGIN."
} >&2

# --- Draft mode: rule files instead of the import ------------------------------------------------

# This repository's URL: the value of drafted location rules, the project's new home
# (specs/008-import-rule-drafts research.md R4)
home_url=https://github.com/shogotsuneto/monorepo-public

if [ "$draft_given" = 1 ]; then
  # The copied entries (name, source path, kind) and the files whose names give a marker
  : > "$tmp/d-entries"
  : > "$tmp/d-marks"
  i=0
  while [ "$i" -lt "$n_e" ]; do
    if [ -z "${e_why[$i]}" ]; then
      kind=f
      [ "${e_mode[$i]}" != 120000 ] || kind=l
      printf '%s\0%s\0%s\0' "${e_name[$i]}" "${e_src[$i]}" "$kind" >> "$tmp/d-entries"
      m=$(name_markers "${e_name[$i]}")
      [ -z "$m" ] || printf '%s\0%s\0' "${e_name[$i]}" "${m# }" >> "$tmp/d-marks"
    fi
    i=$((i + 1))
  done
  # A private source's location (R4) and its single names (R5), as the private-location check
  # parses them; names that this repository's URL holds are public already
  d_host=""
  d_path=""
  : > "$tmp/d-names"
  if [ "$visibility" = private ]; then
    if is_url "$source_loc" && [ -n "$host" ]; then
      d_path=${path_part%/}
      d_path=${d_path%.git}
      [ -z "$d_path" ] || d_host=$host
    fi
    for n in "$host" "$owner" "${repo_name%.git}"; do
      [ "${#n}" -ge 3 ] && [ "$n" != "$name" ] || continue
      case "$home_url" in *"$n"*) continue ;; esac
      printf '%s\n' "$n" >> "$tmp/d-names"
    done
  fi
  # File names: a name a given rule file has gets -2, -3, ... (R9)
  draft_name() {
    local base=$1 n=2 cand=$1.tsv
    while :; do
      case "$rule_names" in *" $cand/ "*) ;; *) break ;; esac
      cand=$base-$n.tsv
      n=$((n + 1))
    done
    printf '%s' "$cand"
  }
  sname=$(draft_name secrets)
  rname=$(draft_name rules)
  cat > "$tmp/draft.pl" <<'PERL'
# Writes the draft rule files (specs/008-import-rule-drafts research.md R2-R6, data-model.md). The
# found values come from gitleaks' report and go straight into the secret file: they are never
# printed. The copy is simulated in the order the import applies the rules (secret file, then the
# other), so that every drafted replace rule matches (R3).
use strict;
use warnings;
use JSON::PP;
my ($tmp, $stage, $report, $cut, $sname, $rname) = @ARGV;
my ($host, $lpath, $home) = ($ENV{D_HOST}, $ENV{D_PATH}, $ENV{D_HOME});
(my $home_bare = $home) =~ s{^https://}{};
sub slurp {
  my ($f) = @_;
  open(my $h, '<:raw', $f) or die "cannot read $f: $!\n";
  local $/;
  my $c = <$h>;
  close $h;
  return defined $c ? $c : '';
}
sub records { my ($f) = @_; my $c = slurp($f); return split(/\0/, $c, -1); }
sub spew { my ($f, $c) = @_; open(my $h, '>:raw', $f) or die "cannot write $f: $!\n"; print $h $c; close $h or die "cannot write $f: $!\n"; }

# The copy: per entry its current path, its content (a symlink: its target), binary or not
my (@names, %src, %cur, %content, %bin, %link);
my @e = records("$tmp/d-entries");
while (@e >= 3) {
  my ($n, $s, $k) = splice(@e, 0, 3);
  push @names, $n;
  $src{$n} = $s;
  $cur{$n} = $n;
  $link{$n} = $k eq 'l';
  $content{$n} = $link{$n} ? readlink("$stage/$n") : slurp("$stage/$n");
  $bin{$n} = !$link{$n} && index(substr($content{$n}, 0, 8000), "\0") >= 0;
}
my %marks;
my @m = records("$tmp/d-marks");
while (@m >= 2) { my ($n, $r) = splice(@m, 0, 2); $marks{$n} = $r; }

# Where a string occurs now: the entries whose path or content holds it
sub where {
  my ($s) = @_;
  return grep { index($cur{$_}, $s) >= 0 || index($content{$_}, $s) >= 0 } @names;
}
# Applies a rule as the import does: paths, symlink targets and text contents; a binary file is
# left out by the import, so its content stays
sub apply {
  my ($s, $v) = @_;
  for my $n (@names) {
    $cur{$n} =~ s/\Q$s\E/$v/g;
    $content{$n} =~ s/\Q$s\E/$v/g unless $bin{$n};
  }
}

# The findings
my @findings;
if (-s $report) {
  my $j = JSON::PP->new->utf8->decode(slurp($report));
  for my $f (@$j) {
    my ($file, $secret) = ($f->{File}, $f->{Secret});
    utf8::encode($file);
    utf8::encode($secret) if defined $secret;
    my $i = index($file, $cut);
    $file = substr($file, $i + length $cut) if $i >= 0;
    push @findings, { file => $file, line => $f->{StartLine}, rule => $f->{RuleID}, secret => $secret };
  }
}
# A value can be a rule when it is at least 3 bytes, on one line, not inside a value the drafts
# write, and found in its file as reported (R2). Otherwise its file is excluded.
my (%group, %unruleable);
for my $f (sort { $a->{file} cmp $b->{file} || $a->{line} <=> $b->{line} } @findings) {
  my $s = $f->{secret};
  my $ok = defined $s && length($s) >= 3 && $s !~ /[\t\r\n]/
    && index('REDACTED', $s) < 0 && index("$home.git", $s) < 0
    && exists $content{$f->{file}} && index($content{$f->{file}}, $s) >= 0;
  if ($ok) { push @{ $group{$s} }, $f; }
  else { push @{ $unruleable{$f->{file}} }, $f; }
}

# Drafted lines: [file (s or r), text of the line, kind, what it covers (a code computed below)]
my (@sec, @oth);
for my $s (sort { length($b) <=> length($a) || $a cmp $b } keys %group) {
  next unless where($s);    # removed with a longer value already
  push @sec, map { ["# $_->{file}:$_->{line} $_->{rule}"] } @{ $group{$s} };
  push @sec, ["replace\t$s\tREDACTED", 'replace', { findings => $group{$s} }];
  apply($s, 'REDACTED');
}
if (defined $host && $host ne '' && defined $lpath && $lpath ne '') {
  my @forms = (
    ['https form with .git', "https://$host/$lpath.git", "$home.git"],
    ['https form', "https://$host/$lpath", $home],
    ['ssh form with .git', "ssh://git\@$host/$lpath.git", "$home.git"],
    ['ssh form', "ssh://git\@$host/$lpath", $home],
    ['scp form with .git', "git\@$host:$lpath.git", "$home.git"],
    ['scp form', "git\@$host:$lpath", $home],
    ['bare form with .git', "$host/$lpath.git", "$home_bare.git"],
    ['bare form', "$host/$lpath", $home_bare],
  );
  for my $f (sort { length($b->[1]) <=> length($a->[1]) } @forms) {
    my ($form, $s, $v) = @$f;
    next if index($v, $s) >= 0;
    my @in = where($s);
    next unless @in;
    push @oth, [undef, 'comment', { form => $form, in => [@in] }];
    push @oth, ["replace\t$s\t$v", 'replace', { form => $form, in => [@in] }];
    apply($s, $v);
  }
}
# Exclusions in force, by source path (R6)
my %excl;
for my $n (keys %marks) { push @{ $excl{$n} }, $marks{$n}; }
for my $n (keys %unruleable) {
  push @{ $excl{$n} }, map { "a scan finding that cannot be a rule: \0$_->{file}\0:$_->{line} $_->{rule}" } @{ $unruleable{$n} };
}
for my $n (sort { $src{$a} cmp $src{$b} } grep { exists $src{$_} } keys %excl) {
  push @oth, [undef, 'excomment', { n => $n }];
  push @oth, ["exclude\t$src{$n}", 'exclude', { n => $n }];
}
# Notes: files, not excluded, in which a single name still occurs as a word (R5)
my @single = grep { $_ ne '' } split(/\n/, slurp("$tmp/d-names"));
my @noted;
for my $n (@names) {
  next if $bin{$n} || $link{$n} || exists $excl{$n};
  push @noted, $n if grep { $content{$n} =~ /(?<![A-Za-z0-9_])\Q$_\E(?![A-Za-z0-9_])/ } @single;
}
push @oth, [undef, 'note', { in => [@noted] }] if @noted;

# Paths are shown as they will be published: with the drafted rules applied (spec FR-005)
sub shown { my ($p) = @_; return exists $cur{$p} ? $cur{$p} : $p; }
sub expand { my ($t) = @_; $t =~ s/\0([^\0]*)\0/shown($1)/ge; return $t; }
sub paths { return join(', ', sort map { shown($_) } @_); }
my ($stext, $rtext, $block) = ('', '', '');
my $ln = 0;
for my $l (@sec) {
  $ln++;
  $stext .= "$l->[0]\n";
  next unless defined $l->[1];
  my $what = join(', ', map { shown($_->{file}) . ":$_->{line} $_->{rule}" } @{ $l->[2]{findings} });
  $block .= "$sname\t$ln\treplace\t$what\n";
}
$ln = 0;
for my $l (@oth) {
  $ln++;
  my ($text, $kind, $d) = @$l;
  if ($kind eq 'comment') { $text = "# location ($d->{form}): " . paths(@{ $d->{in} }); }
  elsif ($kind eq 'excomment') { $text = '# ' . expand(join('; ', @{ $excl{ $d->{n} } })); }
  elsif ($kind eq 'note') { $text = '# a single name of the source occurs in: ' . paths(@{ $d->{in} }); }
  $rtext .= "$text\n";
  if ($kind eq 'replace') { $block .= "$rname\t$ln\treplace\tlocation ($d->{form}): " . paths(@{ $d->{in} }) . "\n"; }
  elsif ($kind eq 'exclude') { $block .= "$rname\t$ln\texclude\t" . shown($d->{n}) . ' [' . expand(join('; ', @{ $excl{ $d->{n} } })) . "]\n"; }
  elsif ($kind eq 'note') { $block .= "$rname\t$ln\tnote\ta single name of the source occurs in: " . paths(@{ $d->{in} }) . "\n"; }
}
spew("$tmp/d-secrets", $stext);
spew("$tmp/d-rules", $rtext);
spew("$tmp/d-block", $block);
PERL
  D_HOST=$d_host D_PATH=$d_path D_HOME=$home_url perl "$tmp/draft.pl" "$tmp" "$stage" "$tmp/report.json" \
    "/$(basename "$tmp")/stage/" "$sname" "$rname" || die "drafting the rules failed; nothing was written"
  if [ ! -s "$tmp/d-secrets" ] && [ ! -s "$tmp/d-rules" ]; then
    echo "Nothing to draft (no file was written)." >&2
    exit 0
  fi
  mkdir -p "$draft_dir"
  use=""
  f=0
  while [ "$f" -lt "$rules_n" ]; do
    use="$use --rules ${rules_files[$f]}"
    f=$((f + 1))
  done
  if [ -s "$tmp/d-secrets" ]; then
    cat "$tmp/d-secrets" > "$draft_dir/$sname"
    use="$use --rules $draft_dir/$sname"
  fi
  if [ -s "$tmp/d-rules" ]; then
    cat "$tmp/d-rules" > "$draft_dir/$rname"
    use="$use --rules $draft_dir/$rname"
  fi
  {
    echo
    echo "Draft written to $draft_dir (nothing was imported):"
    while IFS="$tab" read -r file num kind what; do
      printf '  %-20s %-9s %s\n' "$file line $num" "$kind" "$what"
    done < "$tmp/d-block"
    echo "Import with:$use"
  } >&2
  exit 0
fi

if [ "$reviewed" = 0 ]; then
  printf '\nType yes to confirm that the import spec (%s) was approved and that you reviewed the\nlist above for secrets, personal data and anything else that may not be published: ' "$spec_dir" >&2
  answer=""
  read -r answer || [ -n "$answer" ] || die "no answer; nothing was imported (use --reviewed only after reviewing)"
  [ "$answer" = yes ] || die "declined; nothing was imported"
fi

# --- Step 7: write and commit --------------------------------------------------------------------

ts=$(date -u +%Y-%m-%dT%H:%M:%SZ)
export GIT_AUTHOR_DATE=$ts GIT_COMMITTER_DATE=$ts

writing=1
mkdir -p projects
mv "$stage" "$dest"

{
  echo "Import $name from $recorded at $(printf '%s' "$commit" | cut -c1-12)"
  echo
  echo "Files only: the tracked files of $recorded"
  echo "at commit $commit,"
  echo "copied by tools/import/import.sh (specs/005-import-procedure)."
  echo "$history_sentence"
  [ "$differs" = 0 ] \
    || echo "The copy differs from that commit: $n_replaced file(s) replaced, $n_renamed renamed, $n_excluded excluded, listed in ORIGIN."
  echo
  echo "Source: $recorded"
  echo "Source-Commit: $commit"
} > "$tmp/message"

if [ "$history" = reachable ]; then
  history_value="in the source repository, archived"
else
  history_value="not readable here"
fi
{
  echo "# Where this project came from. Written by tools/import/import.sh (specs/005-import-procedure)."
  echo "source: $recorded"
  echo "commit: $commit"
  echo "imported: ${ts%%T*}"
  echo "history: $history_value"
  # The differences from the source commit, by path only (specs/007-import-replacement,
  # contracts/origin-record.md): no reason, count or rule is recorded.
  for kind in replaced renamed excluded; do
    LC_ALL=C sort -u "$tmp/diff-$kind" | while IFS= read -r p; do echo "$kind: $p"; done
  done
} > "$dest/ORIGIN"

# The not-yet-integrated mark: a .bazelignore line and an entry in the README list
# (research.md R4). Both are removed by the project's integration pull request.
[ ! -s .bazelignore ] || [ -z "$(tail -c 1 .bazelignore)" ] || echo >> .bazelignore
echo "$dest" >> .bazelignore

start='<!-- not-yet-integrated:start -->'
end='<!-- not-yet-integrated:end -->'
[ "$(grep -cxF -- "$start" README.md 2> /dev/null || true)" = 1 ] \
  && [ "$(grep -cxF -- "$end" README.md 2> /dev/null || true)" = 1 ] \
  || die "README.md needs exactly one '$start' and one '$end' line for the list of projects not yet integrated"
entry="- \`$dest/\`: imported ${ts%%T*}"
awk -v start="$start" -v end="$end" -v entry="$entry" '
  $0 == start { print; inlist = 1; n = 0; next }
  inlist && $0 == end {
    list[++n] = entry
    for (i = 2; i <= n; i++) {          # insertion sort: the list stays sorted by name
      v = list[i]
      for (j = i - 1; j >= 1 && list[j] > v; j--) list[j + 1] = list[j]
      list[j + 1] = v
    }
    for (i = 1; i <= n; i++) print list[i]
    print; inlist = 0; next
  }
  inlist { if ($0 ~ /[^[:space:]]/) list[++n] = $0; next }
  { print }' README.md > "$tmp/README.md"
cat "$tmp/README.md" > README.md

if [ -n "$names_source_files" ] && grep -qwF -f "$tmp/tokens" "$dest/ORIGIN" "$tmp/message"; then
  die "the record or the commit message names the private source; nothing was committed"
fi

# -f: a file the source tracks is committed even if this repository's .gitignore matches it
git add -f -- "$dest"
git add -- .bazelignore README.md
git commit -q -F "$tmp/message"
committed=1
git rev-parse HEAD
