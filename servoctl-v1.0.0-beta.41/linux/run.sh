#!/bin/sh
# First-time run helper for servoctl on Linux: makes the program runnable and lets your user open
# USB serial ports (asks for your password once). After this, just run ./servoctl
cd "$(dirname "$0")"
chmod +x ./servoctl
if [ ! -f /etc/udev/rules.d/60-servoctl.rules ]; then
  echo "Installing a udev rule so the servo board is usable at once (asks for your password)."
  sudo install -m 644 60-servoctl.rules /etc/udev/rules.d/60-servoctl.rules \
    && sudo udevadm control --reload-rules && sudo udevadm trigger --subsystem-match=tty \
    && echo "Done. If the board is already plugged in, unplug and replug it."
fi
if ! id -nG "$USER" | grep -qw dialout; then
  sudo usermod -aG dialout "$USER" && echo "Added you to 'dialout' as well (takes effect after the next log-in)."
fi
exec ./servoctl "$@"
