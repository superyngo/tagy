#!/usr/bin/env bash
# Generates spike/corpus/10mb/ timing fixtures for the O4 spike
# (docs/plan/2026-11-30-o4-spike.md steps 5-6). Not committed; see
# spike/corpus/README.md.
set -euo pipefail
cd "$(dirname "$0")"
python3 gen-10mb.py
