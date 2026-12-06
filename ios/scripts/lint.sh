#!/bin/sh
# Source rules for the iPhone app (feature 017, FR-012, FR-024). Fails with file:line on:
#   a. literal user-facing text in Text("…"), Text(verbatim: "…"), Button("…"), Label("…"),
#      TextField("…"), Toggle("…"), .navigationTitle("…") and .alert("…"): strings come from
#      l10n.t("…") (App/Language.swift). Allowed in #Preview / PreviewProvider blocks and in
#      UI/Theme/ (generated). Text(verbatim: value) with a non-literal is fine: it shows a
#      string that was already localized or formatted.
#   b. print( anywhere (use Logger).
#   c. privacy: .public in a Logger interpolation (nothing personal or secret is public).
# Comment-only lines are ignored. Usage: ios/scripts/lint.sh
set -eu
cd "$(dirname "$0")/../Manbitna"

# Lines that may stay: the placeholder root view, replaced by the real root (file<TAB>exact line text).
ALLOW_FILE='./App/ManbitnaApp.swift'
ALLOW_TEXT='Text(verbatim: "Manbitna")'

program='
function count(s, ch,   n, t) { t = s; n = gsub(ch, "", t); return n }
FNR == 1 {
  inprev = 0; opened = 0; depth = 0
  theme = (FILENAME ~ /^\.\/UI\/Theme\//)
}
{
  line = $0
  if (line ~ /^[ \t]*\/\//) next

  if (!inprev && (line ~ /#Preview/ || line ~ /PreviewProvider/)) { inprev = 1; opened = 0; depth = 0 }
  if (inprev) {
    o = count(line, "[{]"); c = count(line, "[}]")
    depth += o - c
    if (o > 0) opened = 1
    if (opened && depth <= 0) inprev = 0
  }

  where = FILENAME ":" FNR ": "
  sub(/^\.\//, "ios/Manbitna/", where)

  if (line ~ /(^|[^A-Za-z0-9_.])print[(]/) { print where "print( is not allowed; use Logger"; bad++ }
  if (line ~ /privacy:[ \t]*[.]public/) { print where "privacy: .public is not allowed in a Logger interpolation"; bad++ }

  if (inprev || theme) next
  if (FILENAME == allow_file && index(line, allow_text) > 0) next
  if (line ~ /(^|[^A-Za-z0-9_])(Text|Button|Label|TextField|Toggle)[(]("|verbatim:[ \t]*")/ ||
      line ~ /[.](navigationTitle|alert)[(]"/) {
    print where "literal user-facing text; use l10n.t(\"…\")"; bad++
  }
}
END { exit (bad > 0) }
'

status=0
find . -name '*.swift' | sort | xargs awk -v allow_file="$ALLOW_FILE" -v allow_text="$ALLOW_TEXT" "$program" || status=1
exit "$status"
