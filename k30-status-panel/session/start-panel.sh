#!/bin/sh
set -eu

ROOT=/home/shingbd/projects/k30-status-panel
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
export SEATD_VTBOUND=0
export LIBSEAT_BACKEND=seatd
# drm alone would skip libinput, so the touchscreen would never appear.
export WLR_BACKENDS=drm,libinput
export WLR_DRM_DEVICES=/dev/dri/card0
unset WLR_LIBINPUT_NO_DEVICES
export WLR_RENDERER="${WLR_RENDERER:-gles2}"
export XDG_SESSION_TYPE=wayland
export XDG_CURRENT_DESKTOP=k30-panel

# Keep the headless remote compositor's sockets out of this session.
unset SWAYSOCK WAYLAND_DISPLAY DISPLAY

# Backlight needs root. Try, then leave a clear hint if it stays off.
if command -v lmi-power >/dev/null 2>&1; then
    if ! lmi-power backlight brightness 900 >/tmp/k30-panel-backlight.log 2>&1; then
        echo "backlight: needs owner sudo: sudo lmi-power backlight brightness 900" >>/tmp/k30-panel-backlight.log
    fi
fi

if ! pgrep -u "$(id -u)" -x seatd >/dev/null 2>&1; then
    seatd -u "$(id -un)" -g video -l info >/tmp/k30-seatd.log 2>&1 &
    i=0
    while [ ! -S /run/seatd.sock ] && [ "$i" -lt 25 ]; do
        i=$((i + 1))
        sleep 0.1
    done
fi

exec sway -c "$ROOT/session/sway.conf"
