#!/usr/bin/env python3
"""Generates spike/corpus/10mb/*.xml timing fixtures for the O4 spike's
edit-pipeline and load-timing measurements (docs/plan/2026-11-30-o4-spike.md
steps 5-6). Run by gen-10mb.sh; not committed (generated corpus data, like
the rest of spike/corpus/).

xml-flat.xml: wide (not deep) nesting — <catalog><section><item>...</item>
...</section>...</catalog> — repeated until the file reaches TARGET_BYTES.
"""
import os

OUT = os.path.join(os.path.dirname(__file__), "10mb")
TARGET_BYTES = 10 * 1024 * 1024
ITEMS_PER_SECTION = 100


def item(i, j):
    idx = f"{i}-{j}"
    prev = f"{i}-{j - 1}" if j > 0 else f"{i}-last"
    return (
        f'    <item ref="i{idx}" status="active">\n'
        f"      <title>Item {idx} title text</title>\n"
        f"      <body>Filler text for item {idx}, padded to a realistic "
        f"paragraph length so the generated document reaches its target "
        f"size without being a degenerate fixture.</body>\n"
        f'      <ref target="i{prev}"/>\n'
        f"    </item>\n"
    )


def section(i):
    parts = [f'  <section id="s{i}" kind="prose">\n']
    parts.extend(item(i, j) for j in range(ITEMS_PER_SECTION))
    parts.append("  </section>\n")
    return "".join(parts)


def main():
    os.makedirs(OUT, exist_ok=True)
    path = os.path.join(OUT, "xml-flat.xml")
    with open(path, "w") as f:
        header = '<?xml version="1.0" encoding="UTF-8"?>\n<catalog>\n'
        f.write(header)
        size = len(header)
        i = 0
        while size < TARGET_BYTES:
            chunk = section(i)
            f.write(chunk)
            size += len(chunk)
            i += 1
        f.write("</catalog>\n")
    print(f"wrote {path} ({os.path.getsize(path)} bytes, {i} sections)")


if __name__ == "__main__":
    main()
