#!/bin/sh
# Installs the .deb in a clean Debian or Ubuntu container with only the packages it asks for,
# starts Aria on the display it is given, and removes the package.
# Usage, as root in the container: test-deb.sh <deb>
set -eu

export DEBIAN_FRONTEND=noninteractive
apt-get update -q
apt-get install -y -q --no-install-recommends "$1"
useradd -m tester
su tester -c "DISPLAY=$DISPLAY $(dirname "$0")/start-test.sh /usr/bin/aria"
apt-get remove -y -q aria-player
[ ! -e /usr/bin/aria ]
[ ! -e /usr/share/applications/aria.desktop ]
echo "OK: installed, started and removed"
