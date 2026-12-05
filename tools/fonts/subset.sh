#!/usr/bin/env bash
# Subset Noto Kufi Arabic and IBM Plex Sans Arabic (feature 012 research R2, task T002).
#
# Run from the repository root:  tools/fonts/subset.sh
# Requires on PATH: pyftsubset and fonttools (pip install fonttools brotli)
#
# Inputs (design/fonts/):
#   NotoKufiArabic[wght].ttf          variable, instanced here to wght 400:700
#   IBMPlexSansArabic-Regular.ttf     static 400
#   IBMPlexSansArabic-SemiBold.ttf    static 600
#   OFL-NotoKufiArabic.txt, OFL-IBMPlexSansArabic.txt
# Outputs (file names are the catalog's `typefaces[].files[]`, design/catalog.json):
#   static/fonts/noto-kufi-arabic.woff2, plex-arabic-400.woff2, plex-arabic-600.woff2  (web, <= 100 KB each)
#   static/fonts/OFL-*.txt                                                             (licence copies)
#   android/app/src/main/res/font/noto_kufi_arabic.ttf, plex_arabic_400.ttf, plex_arabic_600.ttf
#                                                                                      (Android, <= 700 KB together)

set -euo pipefail

SRC_KUFI='design/fonts/NotoKufiArabic[wght].ttf'
SRC_PLEX_400='design/fonts/IBMPlexSansArabic-Regular.ttf'
SRC_PLEX_600='design/fonts/IBMPlexSansArabic-SemiBold.ttf'

for f in "$SRC_KUFI" "$SRC_PLEX_400" "$SRC_PLEX_600"; do
  if [[ ! -f "$f" ]]; then
    echo "error: $f not found; run this script from the repository root" >&2
    exit 1
  fi
done

for tool in pyftsubset fonttools; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "error: $tool not found; install with: pip install fonttools brotli" >&2
    exit 1
  fi
done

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

WEB=static/fonts
AND=android/app/src/main/res/font
mkdir -p "$WEB" "$AND"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Kufi: keep only the weights the type scale uses (research R2).
fonttools varLib.instancer -q "$SRC_KUFI" wght=400:700 --output "$work/kufi.ttf"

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

# (source, web name, Android name)
FONTS=(
  "$work/kufi.ttf" noto-kufi-arabic.woff2 noto_kufi_arabic.ttf
  "$SRC_PLEX_400" plex-arabic-400.woff2 plex_arabic_400.ttf
  "$SRC_PLEX_600" plex-arabic-600.woff2 plex_arabic_600.ttf
)

status=0
ttf_total=0
size_of() { wc -c <"$1" | tr -d ' '; }

for ((i = 0; i < ${#FONTS[@]}; i += 3)); do
  src="${FONTS[i]}" web="$WEB/${FONTS[i + 1]}" and="$AND/${FONTS[i + 2]}"
  subset "$src" "$web" --flavor=woff2
  subset "$src" "$and"
  bytes=$(size_of "$web")
  echo "$web: $((bytes / 1024)) KB"
  if ((bytes > 100 * 1024)); then
    echo "error: $web exceeds the 100 KB budget" >&2
    status=1
  fi
  bytes=$(size_of "$and")
  ttf_total=$((ttf_total + bytes))
  echo "$and: $((bytes / 1024)) KB"
done

cp design/fonts/OFL-NotoKufiArabic.txt design/fonts/OFL-IBMPlexSansArabic.txt "$WEB/"

echo "Android TTFs total: $((ttf_total / 1024)) KB"
if ((ttf_total > 700 * 1024)); then
  echo "error: Android TTFs exceed the 700 KB budget" >&2
  status=1
fi

exit "$status"
