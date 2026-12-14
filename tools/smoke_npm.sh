#!/bin/sh
# Smoke-test an absolute archive path against the expected Node platform and CLI version.
set -eu
archive=${1:?archive}
platform=${2:?platform}
version=${3:?version}
actual=$(node -p 'process.platform + "-" + process.arch')
if [ "$actual" != "$platform" ]; then
  echo "Expected $platform, running on $actual" >&2
  exit 1
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
echo '{"private":true}' > package.json
pnpm add --offline --ignore-scripts "$archive"
cli="$PWD/node_modules/.bin/blackhole"
git init -q repo
cd repo
actual=$("$cli" --version)
if [ "$actual" != "blackhole $version" ]; then
  echo "Expected blackhole $version, got $actual" >&2
  exit 1
fi
echo 'export const value = 1' > example.ts
git add example.ts
"$cli" check
status=0
"$cli" init > "$work/init.log" || status=$?
test "$status" = 1
grep -F 'not guarded: origin names no GitHub repository' "$work/init.log"

check_stop_hooks() (
  export PATH="$1:$PATH"
  test "$(command -v blackhole)" = "$1/blackhole"
  for settings in .claude/settings.json .codex/hooks.json; do
    hook=$(node -p 'require("./" + process.argv[1]).hooks.Stop[0].hooks[0].command' "$settings")
    test -n "$hook"
    status=0
    printf '{}\n' | sh -c "$hook" > "$work/hook.log" 2>&1 || status=$?
    test "$status" = "$2"
    if [ "$2" = 2 ]; then
      grep -F 'blackhole: cannot verify' "$work/hook.log"
      if grep -F 'sentinel' "$work/hook.log"; then exit 1; fi
    fi
  done
)

check_stop_hooks "$work/node_modules/.bin" 0
cp -R "$work/node_modules/@gaspardip/blackhole/." "$work/copy"
check_stop_hooks "$work/copy" 0
printf 'echo sentinel\nexit 0\n' > "$work/copy/native/$platform/blackhole"
check_stop_hooks "$work/copy" 2

echo '// remove this comment' > example.ts
status=0
"$cli" check > findings || status=$?
cat findings
test "$status" = 1
grep -F 'example.ts:1:1 ts/no-comments' findings
