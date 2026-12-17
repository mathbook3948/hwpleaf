#!/usr/bin/env bash
set -euo pipefail

work="${1:-${TMPDIR:-/tmp}/hwpleaf-sweep}"
manifest="$(cd "$(dirname "$0")/../.." && pwd)/Cargo.toml"

libraries=(
  "hwplib https://github.com/neolord0/hwplib db5269ff723e88626403e3f2b7335ef77213b4f9"
  "hwpxlib https://github.com/neolord0/hwpxlib 5c41a49b6af635cc2e9fa36f3b85f737e69ffb2b"
  "hwp-rs https://github.com/hahnlee/hwp-rs e41e7b427e131bea298c708d8a1c5e71dbf625b7"
)

mkdir -p "$work"
for library in "${libraries[@]}"; do
  read -r name url commit <<<"$library"
  if [ ! -d "$work/$name/.git" ]; then
    git init --quiet "$work/$name"
    git -C "$work/$name" fetch --quiet --depth 1 "$url" "$commit"
    git -C "$work/$name" checkout --quiet FETCH_HEAD
  fi
done

cargo build --quiet --release --manifest-path "$manifest" --example to_markdown
binary="$(cargo metadata --format-version 1 --no-deps --manifest-path "$manifest" | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')/release/examples/to_markdown"

read_files=0
errors=0
failures=0
while IFS= read -r -d '' file; do
  read_files=$((read_files + 1))
  status=0
  timeout 10 "$binary" "$file" >/dev/null 2>&1 || status=$?
  case "$status" in
    0) ;;
    1) errors=$((errors + 1)) ;;
    *)
      failures=$((failures + 1))
      echo "exit $status: $file"
      ;;
  esac
done < <(find "$work" \( -name '*.hwp' -o -name '*.hwpx' \) -not -path '*/.git/*' -print0)

echo "$read_files files, $errors read as errors, $failures panics or timeouts"
[ "$failures" -eq 0 ]
