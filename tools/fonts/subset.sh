#!/usr/bin/env bash
# Subset the Readex Pro and Rubik variable fonts (research R3, task T021).
#
# Run from the repository root:  tools/fonts/subset.sh
# Requires: pyftsubset (pip install fonttools brotli)
#
# Inputs:  design/fonts/ReadexPro-VF.ttf, design/fonts/Rubik-VF.ttf, design/fonts/OFL.txt
# Outputs:
#   static/fonts/readex-pro.woff2            (web, <= 100 KB)
#   static/fonts/rubik.woff2                 (web, <= 100 KB)
#   static/fonts/OFL.txt                     (licence copy)
#   android/app/src/main/res/font/readex_pro.ttf  (Android, together <= 700 KB
#   android/app/src/main/res/font/rubik.ttf        with the other TTF)
#
# Size note: no weight-axis limiting is applied. The full variation axes are kept
# (Readex Pro wght 160-700 plus HEXP; Rubik wght 300-900). With these inputs the
# woff2 outputs are about 82 KB and 69 KB, within budget, so the
# `fonttools varLib.instancer` fallback described in plan.md is not needed.
# If a future font revision exceeds 100 KB, pin the axes with:
#   fonttools varLib.instancer <in> wght=400:700 [HEXP=0 for Readex Pro]
# before the pyftsubset calls below, and document it here.

set -euo pipefail

if [[ ! -f design/fonts/ReadexPro-VF.ttf || ! -f design/fonts/Rubik-VF.ttf ]]; then
  echo "error: run this script from the repository root (design/fonts/ not found)" >&2
  exit 1
fi

if ! command -v pyftsubset >/dev/null 2>&1; then
  echo "error: pyftsubset not found; install with: pip install fonttools brotli" >&2
  exit 1
fi

# Unicode ranges to keep:
#   U+0020-007E  Basic Latin
#   U+00A0-00FF  Latin-1 (French accents, guillemets)
#   U+0600-06FF  Arabic (includes Arabic-Indic digits U+0660-0669 and U+06F0-06F9)
#   U+0750-077F  Arabic Supplement
#   U+FB50-FDFF  Arabic Presentation Forms-A
#   U+FE70-FEFF  Arabic Presentation Forms-B
#   U+2000-206F  General punctuation, incl. bidi marks/isolates U+200E, U+200F, U+2066-2069
#   U+20AC       Euro sign
UNICODES='U+0020-007E,U+00A0-00FF,U+0600-06FF,U+0750-077F,U+FB50-FDFF,U+FE70-FEFF,U+2000-206F,U+20AC'

# name IDs: copyright, family, subfamily, unique ID, full name, version, PostScript name,
# typographic family/subfamily, variations PostScript name prefix.
NAME_IDS='0,1,2,3,4,5,6,16,17,25'

SRC_READEX='design/fonts/ReadexPro-VF.ttf'
SRC_RUBIK='design/fonts/Rubik-VF.ttf'

mkdir -p static/fonts android/app/src/main/res/font

subset() {
  local src="$1" out="$2"
  shift 2
  pyftsubset "$src" \
    --unicodes="$UNICODES" \
    --layout-features='*' \
    --no-hinting \
    --name-IDs="$NAME_IDS" \
    "$@" \
    --output-file="$out"
}

# Web: woff2
subset "$SRC_READEX" static/fonts/readex-pro.woff2 --flavor=woff2
subset "$SRC_RUBIK" static/fonts/rubik.woff2 --flavor=woff2

# Android: plain TTF (no flavor)
subset "$SRC_READEX" android/app/src/main/res/font/readex_pro.ttf
subset "$SRC_RUBIK" android/app/src/main/res/font/rubik.ttf

cp design/fonts/OFL.txt static/fonts/OFL.txt

# Budget check (plan.md): woff2 <= 100 KB each; both Android TTFs <= 700 KB together.
size_of() { wc -c <"$1"; }
status=0

for f in static/fonts/readex-pro.woff2 static/fonts/rubik.woff2; do
  bytes=$(size_of "$f")
  echo "$f: $((bytes / 1024)) KB"
  if (( bytes > 100 * 1024 )); then
    echo "error: $f exceeds the 100 KB budget" >&2
    status=1
  fi
done

ttf_total=0
for f in android/app/src/main/res/font/readex_pro.ttf android/app/src/main/res/font/rubik.ttf; do
  bytes=$(size_of "$f")
  ttf_total=$((ttf_total + bytes))
  echo "$f: $((bytes / 1024)) KB"
done
echo "Android TTFs total: $((ttf_total / 1024)) KB"
if (( ttf_total > 700 * 1024 )); then
  echo "error: Android TTFs exceed the 700 KB budget" >&2
  status=1
fi

exit "$status"
