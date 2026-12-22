#!/usr/bin/env bash
# Explicitly launched by the user. Does not store the authorization URL.
cd "$(dirname "$0")/.." || exit 1
python3 -I .deps/chiaki-ng/scripts/psn-account-id.py
result=$?
echo
read -r -p '请保管好账号信息，按回车关闭终端。' _
exit "$result"
