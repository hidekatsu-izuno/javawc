#!/usr/bin/env bash
# Self-contained SoundFont, independent of host instruments or audio devices.
set -euo pipefail
exec bash "$(dirname "$0")/compare-headless-sound.sh" MidiBankProbe
