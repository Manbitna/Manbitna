#!/bin/sh
# Copies each feature's OpenAPI contract into its generator target (feature 017, research R3).
# SwiftPM plugins only read files inside the target. `--check` fails when a copy is stale (CI).
set -eu
cd "$(dirname "$0")"
root=../..
status=0
for pair in Workspace001:001-school-workspace-access Students002:002-student-family-records \
    Scheduling003:003-staff-groups-timetable Attendance004:004-attendance-and-cover \
    Inbox005:005-school-inbox Demo010:010-demo-school \
    Tuition006:006-family-tuition Home012:012-school-styles-redesign \
    Inventory021:021-school-inventory Directories018:018-school-directories \
    Suggestions030:030-suggestion-box Conversations031:031-school-conversations \
    Progress029:029-student-progress ExtraSessions039:039-exceptional-session \
    Presence038:038-guardian-presence-request Behaviour040:040-behaviour-notes \
    Notifications037:037-mobile-push-notifications NotificationCenter041:041-notification-center \
    Spotlight044:044-spotlight Activities047:047-school-events PupilAbsences059:059-announced-absence \
    Reading060:060-sheet-photo-reading Changes066:066-easy-timetable-changes; do
  module=${pair%%:*}; spec=${pair#*:}
  src="$root/specs/$spec/contracts/openapi.yaml"; dst="Sources/$module/openapi.yaml"
  if [ "${1:-}" = "--check" ]; then
    cmp -s "$src" "$dst" || { echo "stale: $dst (run ios/ManbitnaAPI/sync-contracts.sh)"; status=1; }
  else
    mkdir -p "Sources/$module"; cp "$src" "$dst"
    mkdir -p "Sources/$module"; [ -f "Sources/$module/Module.swift" ] || echo "// Generated client for $module: see openapi.yaml (feature 017, research R3)." > "Sources/$module/Module.swift"
    printf 'generate:\n  - types\n  - client\naccessModifier: public\nnamingStrategy: idiomatic\n' > "Sources/$module/openapi-generator-config.yaml"
  fi
done
exit $status
