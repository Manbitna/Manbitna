#!/bin/sh
# Try the demo build on your own iPhone (feature 017), before the Apple Developer membership.
#
#   ios/scripts/phone.sh <TEAM_ID>              the demo school, served from this Mac on the Wi-Fi
#   ios/scripts/phone.sh <TEAM_ID> production   your real school on https://manbitna.com (scheme Manbitna)
#   ios/scripts/phone.sh stop                   stop the demo server
#
# TEAM_ID: Xcode > Settings > Accounts > your Apple ID > the "Personal Team" ID (a free Apple ID
# works; apps signed that way expire after 7 days). The free team cannot sign push notifications or
# associated domains, so Local.xcconfig drops those entitlements: notifications and universal links
# need the paid membership (infra/README.md, runbook 6).
#
# Then: plug in the iPhone, open ios/Manbitna.xcodeproj, pick the Manbitna-Demo scheme and your
# iPhone, Run. The phone and the Mac must be on the same Wi-Fi. On first launch iOS asks to allow
# local network access: allow it. Fictional data only.
set -eu
cd "$(dirname "$0")/../.."
port=8788
if [ "${1:-}" = stop ]; then exec ios/scripts/devserver.sh stop "$port"; fi
team=${1:?usage: ios/scripts/phone.sh <TEAM_ID> [production] | stop}

# A personal build gets its own bundle id, so it never claims the real one under a personal team.
if [ "${2:-}" = production ]; then
  cat > ios/Config/Local.xcconfig <<CONF
// Written by ios/scripts/phone.sh: your iPhone, your free team, production. Git-ignored.
DEVELOPMENT_TEAM = $team
CODE_SIGN_ENTITLEMENTS[sdk=iphoneos*] =
MANBITNA_BUNDLE_ID = com.manbitna.app.personal
MANBITNA_API_URL = https:/\$()/manbitna.com/api/v1
CONF
  echo "ios/Config/Local.xcconfig: team $team, server https://manbitna.com. Open ios/Manbitna.xcodeproj, scheme Manbitna, your iPhone, Run." >&2
  exit 0
fi

ip=""
for i in en0 en1 en2 en3; do ip=$(ipconfig getifaddr "$i" 2>/dev/null || true); [ -n "$ip" ] && break; done
[ -n "$ip" ] || ip=$(ifconfig | awk '/inet 192\.168\.|inet 10\.|inet 172\.(1[6-9]|2[0-9]|3[01])\./ {print $2; exit}')
[ -n "$ip" ] || { echo "no Wi-Fi address found; connect the Mac to the same Wi-Fi as the iPhone" >&2; exit 1; }

cat > ios/Config/Local.xcconfig <<CONF
// Written by ios/scripts/phone.sh: your iPhone, your free team, the Mac's demo server. Git-ignored.
DEVELOPMENT_TEAM = $team
CODE_SIGN_ENTITLEMENTS[sdk=iphoneos*] =
MANBITNA_BUNDLE_ID = com.manbitna.app.demo.personal
MANBITNA_API_URL = http:/\$()/$ip:$port/api/v1
// Development only: iOS asks before an app talks to a computer on the Wi-Fi.
INFOPLIST_KEY_NSLocalNetworkUsageDescription = يتصل تطبيق التجربة بخادم المدرسة التجريبية على هذه الشبكة.
CONF
echo "ios/Config/Local.xcconfig: team $team, server http://$ip:$port" >&2

MANBITNA_BIND=0.0.0.0 ios/scripts/devserver.sh demo "$port" >/dev/null
echo "Demo server up at http://$ip:$port. Open ios/Manbitna.xcodeproj, scheme Manbitna-Demo, your iPhone, Run." >&2
