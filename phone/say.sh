#!/bin/sh
# Did it build? If not, only what matters of the log.
grep -E "warning: " "$1" | grep "phone/Lamp" | sed "s#$PWD/##" | sort -u | cut -c1-200 | head -30
grep -q "BUILD SUCCEEDED" "$1" && exit 0
grep -E "error: |ld: |Undefined symbols" "$1" | sed "s#$PWD/##" | sort -u | cut -c1-300 | head -80
exit 1
