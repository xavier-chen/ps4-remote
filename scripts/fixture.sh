#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/.."
ffmpeg -loglevel error -f lavfi -i smptebars=size=1280x720:rate=60 -frames:v 1 \
  -pix_fmt yuv420p -c:v libx264 -threads 1 -tune zerolatency -bf 0 -f h264 -y tests/bars.h264
