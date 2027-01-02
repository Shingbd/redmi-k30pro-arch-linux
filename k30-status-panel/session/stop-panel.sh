#!/bin/sh
set -eu
# Stop only the DSI panel session. Leave headless Sway, SSH, and serial alone.
pkill -u "$(id -u)" -f '/home/shingbd/projects/k30-status-panel/target/release/k30-status-panel' 2>/dev/null || true
pkill -u "$(id -u)" -f 'sway( -d)? -c /home/shingbd/projects/k30-status-panel/session/sway.conf' 2>/dev/null || true
echo "panel session stop requested"
