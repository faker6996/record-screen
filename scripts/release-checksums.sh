#!/usr/bin/env bash
# Prints checksums under the names the files get on the release page, where GitHub turns spaces into
# dots, so that `sha256sum -c SHA256SUMS.txt` finds the downloads. Renames the files to match.
# usage: release-checksums.sh folder...

set -euo pipefail

for folder in "$@"; do
  for file in "$folder"/*; do
    name="$(basename "$file")"
    name="${name// /.}"
    [ "$file" = "$folder/$name" ] || mv "$file" "$folder/$name"
    (cd "$folder" && sha256sum "$name")
  done
done
