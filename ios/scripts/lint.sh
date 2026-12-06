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

program='
function count(s, ch,   n, t) { t = s; n = gsub(ch, "", t); return n }
# Whether the first string literal of s holds wording: an empty literal, or one made only of
# interpolations, digits and punctuation, shows a value that was already localized or formatted.
function wording(s,   lit) {
  lit = s
  sub(/^[^"]*"/, "", lit)
  sub(/".*$/, "", lit)
  gsub(/\\\(([^()]|\([^()]*\))*\)/, "", lit)
  gsub(/\\u\{[0-9A-Fa-f]+\}/, "", lit)
  gsub(/·|–|—|،|•|…/, "", lit)
  return lit ~ /[A-Za-z]|[^\001-\177]/
}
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
  hit = 0
  if (match(line, /(^|[^A-Za-z0-9_])(Text|Button|Label|TextField|Toggle)[(]("|verbatim:[ \t]*")/)) hit = wording(substr(line, RSTART))
  if (!hit && match(line, /[.](navigationTitle|alert)[(]"/)) hit = wording(substr(line, RSTART))
  if (hit) {
    print where "literal user-facing text; use l10n.t(\"…\")"; bad++
  }
}
END { exit (bad > 0) }
'

status=0
find . -name '*.swift' | sort | xargs awk "$program" || status=1
exit "$status"
