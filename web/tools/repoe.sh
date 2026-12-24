#!/bin/sh
# Holt die Spieltexte von RePoE nach $1, für web/tools/data.py.
set -e
base=https://repoe-fork.github.io/poe2
for lang in "" German/; do
  mkdir -p "$1/${lang}st"
  for file in characters keywords skill_gems skills base_items gem_tags; do curl -fsS -o "$1/$lang$file.json" "$base/$lang$file.min.json"; done
  curl -fsS -o "$1/${lang}Default.json" "$base/${lang}passive_skill_trees/Default.min.json"
  for file in stat_descriptions passive_skill_stat_descriptions; do curl -fsS -o "$1/${lang}st/$file.json" "$base/${lang}stat_translations/$file.min.json"; done
done
