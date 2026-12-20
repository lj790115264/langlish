#!/usr/bin/env bash
# Push Harry Potter ch1 retelling segments one by one through LanglishAnnotator /push.
# 409 = previous toast card not clicked yet -> wait and retry until the user clicks.
BASE="C:/home/code/langlish/downloads/harry-potter-ch1"
URL="http://127.0.0.1:8735/push"
DEADLINE=$(( $(date +%s) + 2700 ))   # 45 min total guard

for i in 01 02 03 04 05 06 07 08 09 10; do
  f="$BASE/seg$i.json"
  ok=0
  while [ "$(date +%s)" -lt "$DEADLINE" ]; do
    code=$(curl -s -o "$BASE/last-resp.txt" -w '%{http_code}' -X POST "$URL" -H "Content-Type: application/json" --data-binary @"$f")
    if [ "$code" = "200" ]; then
      echo "seg$i delivered"
      ok=1
      break
    fi
    if [ "$code" = "409" ]; then
      sleep 5
      continue
    fi
    echo "seg$i unexpected code $code: $(cat "$BASE/last-resp.txt" 2>/dev/null)"
    sleep 5
  done
  if [ "$ok" != "1" ]; then
    echo "TIMEOUT at seg$i — remaining segments NOT delivered"
    exit 2
  fi
done
echo "ALL 10 SEGMENTS DELIVERED"
