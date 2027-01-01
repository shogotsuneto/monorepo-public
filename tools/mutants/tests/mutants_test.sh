#!/usr/bin/env bash
# Tests of tools/mutants/mutants.sh with fake cargo and bazel (lib.sh): the outcome of each Bazel
# exit status, that every file is put back, the checks before starting, the baseline, and the report
# (specs/020-mutation-testing/contracts/commands.md).
. "${TEST_SRCDIR:?}/_main/tools/mutants/tests/lib.sh"

LIB=projects/p/crates/c/src/lib.rs

# bazel test: the outcome the mutated file asks for; the unmutated tree passes
outcome_handler() {
  set_handler bazel <<'END'
fake_bazel() {
  case "$1" in
    query) echo "//projects/p/crates/c:c_test" ;;
    test)
      if grep -q CAUGHT projects/p/crates/c/src/lib.rs; then echo "//projects/p/crates/c:c_test FAILED"; return 3; fi
      if grep -q UNVIABLE projects/p/crates/c/src/lib.rs; then echo "ERROR: build failed"; return 1; fi
      if grep -q TIMEOUT projects/p/crates/c/src/lib.rs; then echo "//projects/p/crates/c:c_test TIMEOUT in 20.0s"; return 3; fi
      if grep -q BROKEN projects/p/crates/c/src/lib.rs; then echo "bazel crashed"; return 37; fi
      return 0 ;;
  esac
}
END
}

# --- Outcomes, and the files put back ---
begin_case "Each Bazel exit status gives its outcome"
outcome_handler
add_mutant "$LIB" 2 CAUGHT "replace one -> u32 with 0"
add_mutant "$LIB" 2 MISSED "replace one -> u32 with 1"
add_mutant "$LIB" 6 UNVIABLE "replace two -> u32 with Default::default()"
add_mutant "$LIB" 6 TIMEOUT "replace two -> u32 with 7"
run_mutants -p c
assert_eq "$status" 0 "a run that finds missed mutants succeeds"
assert_eq "$(cat mutants.out/caught.txt)" "$LIB:2:5: replace one -> u32 with 0"
assert_eq "$(cat mutants.out/missed.txt)" "$LIB:2:5: replace one -> u32 with 1"
assert_eq "$(cat mutants.out/unviable.txt)" "$LIB:6:5: replace two -> u32 with Default::default()"
assert_eq "$(cat mutants.out/timeout.txt)" "$LIB:6:5: replace two -> u32 with 7"
assert_contains "$(printf '%s\n' "$out" | tail -1)" "4 mutants tested in "
assert_contains "$(printf '%s\n' "$out" | tail -1)" "s: 1 caught, 1 missed, 1 timeout, 1 unviable"
assert_clean "every file is back"

begin_case "Any other Bazel status stops the run, with Bazel's output"
outcome_handler
add_mutant "$LIB" 2 BROKEN "replace one -> u32 with 9"
run_mutants -p c
[ "$status" -ne 0 ] || fail "the run should fail"
assert_contains "$out" "bazel crashed"
assert_clean "the file is back"

for signal in INT TERM; do
  begin_case "SIG$signal during a mutant puts the file back"
  set_handler bazel <<END
fake_bazel() {
  case "\$1" in
    query) echo "//projects/p/crates/c:c_test" ;;
    test) if grep -q MUTATED projects/p/crates/c/src/lib.rs; then kill -$signal \$PPID; fi; return 0 ;;
  esac
}
END
  add_mutant "$LIB" 2 MUTATED "replace one -> u32 with 0"
  add_mutant "$LIB" 6 MUTATED "replace two -> u32 with 0"
  run_mutants -p c
  [ "$status" -ne 0 ] || fail "an interrupted run should fail"
  assert_clean "the file is back after SIG$signal"
done

# --- Checks before starting ---
begin_case "Uncommitted changes stop the run before any change"
outcome_handler
add_mutant "$LIB" 2 CAUGHT "replace one -> u32 with 0"
echo "// work in progress" >> "$LIB"
run_mutants -p c
[ "$status" -ne 0 ] || fail "the run should refuse"
assert_contains "$out" "$LIB"
assert_contains "$(cat "$LIB")" "// work in progress" "the person's change is kept"
assert_not_called bazel "test"

begin_case "A mutant left by a killed run stops the run, naming the file"
outcome_handler
add_mutant "$LIB" 2 CAUGHT "replace one -> u32 with 0"
sed -i.bak '2s|.*|    0 /* ~ changed by cargo-mutants ~ */|' "$LIB" && rm "$LIB.bak"
git commit -q -am "a mutant left behind"
run_mutants -p c
[ "$status" -ne 0 ] || fail "the run should refuse"
assert_contains "$out" "$LIB"
assert_contains "$out" "git checkout"
assert_not_called bazel "test"

begin_case "A failing baseline stops the run before any mutant"
set_handler bazel <<'END'
fake_bazel() {
  case "$1" in
    query) echo "//projects/p/crates/c:c_test" ;;
    test) echo "//projects/p/crates/c:c_test FAILED"; return 3 ;;
  esac
}
END
add_mutant "$LIB" 2 CAUGHT "replace one -> u32 with 0"
run_mutants -p c
[ "$status" -ne 0 ] || fail "the run should fail"
assert_contains "$out" "baseline"
assert_eq "$(grep -c '^test ' "$CASE_DIR/bazel.log")" 1 "bazel test ran only for the baseline"
assert_clean

# --- What is passed to the tools ---
begin_case "The crate goes to cargo-mutants; tests tagged no-mutants are left out; the timeout"
outcome_handler
add_mutant "$LIB" 2 CAUGHT "replace one -> u32 with 0"
run_mutants -p c
assert_called cargo "mutants --list --json --diff --package c"
assert_called bazel 'tests(//projects/p/crates/c/...) except attr(tags, "no-mutants", tests(//projects/p/crates/c/...))'
assert_called bazel "--test_timeout=20 //projects/p/crates/c:c_test"
assert_called bazel "--nocache_test_results //projects/p/crates/c:c_test"

# --- The report ---
begin_case "report.json and report.md"
outcome_handler
add_mutant "$LIB" 2 CAUGHT "replace one -> u32 with 0"
add_mutant "$LIB" 6 MISSED "replace two -> u32 with 1"
add_mutant "$LIB" 6 TIMEOUT "replace two -> u32 with 7"
run_mutants -p c
report=mutants.out/report.json
assert_eq "$(jq -r .version "$report")" 1
assert_eq "$(jq -r .tool "$report")" "cargo-mutants 27.1.0"
assert_eq "$(jq -r .commit "$report")" "$(git rev-parse HEAD)"
assert_eq "$(jq -r .base "$report")" null
assert_eq "$(jq -r .scope "$report")" "-p c"
assert_eq "$(jq -r '.mutants | map(.outcome) | join(",")' "$report")" "caught,missed,timeout"
assert_eq "$(jq -r '.mutants[1].name' "$report")" "$LIB:6:5: replace two -> u32 with 1"
md=$(cat mutants.out/report.md)
assert_contains "$md" "3 mutants tested in "
assert_contains "$md" "$LIB:6:5: replace two -> u32 with 1"
assert_contains "$md" "$LIB:6:5: replace two -> u32 with 7"
assert_not_contains "$md" "with 0\`" "caught mutants are not listed"
assert_contains "$md" "<!-- mutants-report v1 -->"
assert_contains "$md" "<details>"
assert_eq "$(sed -n '/^```json$/,/^```$/p' mutants.out/report.md | sed '1d;$d' | jq -r .commit)" "$(git rev-parse HEAD)" \
  "the JSON in report.md is report.json"

begin_case "A second run replaces mutants.out"
outcome_handler
add_mutant "$LIB" 2 CAUGHT "replace one -> u32 with 0"
mkdir -p mutants.out && echo stale > mutants.out/stale.txt
run_mutants -p c
[ ! -e mutants.out/stale.txt ] || fail "mutants.out/stale.txt is left from the earlier run"

# --- Only what a branch changed (--diff) ---
# cargo: also keeps a copy of the diff it is given
diff_handler() {
  set_handler cargo <<'END'
fake_cargo() {
  case "$*" in
    "mutants --version") echo "cargo-mutants 27.1.0" ;;
    *--list*)
      while [ $# -gt 0 ]; do
        if [ "$1" = --in-diff ]; then cp "$2" "$CASE_DIR/given.diff"; fi
        shift
      done
      if [ -f "$CASE_DIR/list.json" ]; then cat "$CASE_DIR/list.json"; else echo "[]"; fi ;;
  esac
}
END
}

begin_case "--diff passes the branch's diff to cargo-mutants, and the report names its base"
diff_handler
main=$(git rev-parse HEAD)
git checkout -q -b topic
sed -i.bak '2s|1|10|' "$LIB" && rm "$LIB.bak"
git commit -q -am "change one"
add_mutant "$LIB" 2 MISSED "replace one -> u32 with 0"
run_mutants --diff main...
assert_eq "$status" 0
assert_called cargo "mutants --list --json --diff --in-diff"
assert_contains "$(cat "$CASE_DIR/given.diff" 2>/dev/null)" "+    10" "the diff given is the branch's"
assert_eq "$(jq -r .base mutants.out/report.json)" "$main"
assert_eq "$(jq -r .commit mutants.out/report.json)" "$(git rev-parse HEAD)"
assert_eq "$(jq -r .scope mutants.out/report.json)" "--diff main..."
assert_clean

begin_case "Mutants of two crates are tested each with its own crate's tests"
diff_handler
add_crate projects/p/crates/d
add_mutant "$LIB" 2 MISSED "replace one -> u32 with 0"
add_mutant projects/p/crates/d/src/lib.rs 2 MISSED "replace one -> u32 with 0"
run_mutants --diff main...
assert_eq "$status" 0
assert_called bazel "--test_timeout=20 //projects/p/crates/c:c_test"
assert_called bazel "--test_timeout=20 //projects/p/crates/d:c_test"
assert_eq "$(grep -c -- '--test_timeout=20 //projects/p/crates/c:c_test' "$CASE_DIR/bazel.log")" 1 "c's mutant only with c's tests"
assert_eq "$(grep -c -- '--test_timeout=20 //projects/p/crates/d:c_test' "$CASE_DIR/bazel.log")" 1 "d's mutant only with d's tests"
assert_clean

begin_case "A diff with no mutants gives an empty report and succeeds"
diff_handler
run_mutants --diff main...
assert_eq "$status" 0
assert_contains "$(printf '%s\n' "$out" | tail -1)" "0 mutants tested in "
assert_eq "$(jq -r '.mutants | length' mutants.out/report.json)" 0
assert_not_called bazel "test"

begin_case "--diff takes a three-dot range"
diff_handler
run_mutants --diff main
[ "$status" -ne 0 ] || fail "a range without ... should fail"
assert_contains "$out" "..."

begin_case "Usage"
run_mutants
[ "$status" -ne 0 ] || fail "no arguments should fail"
assert_contains "$out" "usage"

finish
