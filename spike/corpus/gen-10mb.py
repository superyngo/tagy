#!/usr/bin/env python3
"""Generates spike/corpus/10mb/* timing fixtures for the O4 spike's
edit-pipeline and load-timing measurements (docs/plan/2026-11-30-o4-spike.md
steps 5-6). Run by gen-10mb.sh; not committed (generated corpus data, like
the rest of spike/corpus/).

- xml-flat.xml: wide (not deep) nesting — <catalog><section><item>...</item>
  ...</section>...</catalog> — repeated until the file reaches TARGET_BYTES.
- xml-deep.xml: a single chain of nested <level> elements, each carrying a
  slice of filler text, repeated until TARGET_BYTES — the opposite shape
  from xml-flat.xml, to separate "many siblings" from "many ancestors" in
  the load-timing results.
- html-concat.html: one <article> repeated (as if several real pages were
  concatenated) inside a single <html> document until TARGET_BYTES.
- markdown-long.md: realistic prose sections (headings, paragraphs, a list,
  a code block, a blockquote) repeated until TARGET_BYTES.
"""
import os

OUT = os.path.join(os.path.dirname(__file__), "10mb")
TARGET_BYTES = 10 * 1024 * 1024
ITEMS_PER_SECTION = 100
DEEP_FILL_PER_LEVEL = 5000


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


def gen_xml_flat(path):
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
    print(f"wrote {path} ({os.path.getsize(path)} bytes, {i} <section>s)")


def gen_xml_deep(path):
    filler_line = "Filler text for deep XML nesting timing fixture. " * 8 + "\n"
    with open(path, "w") as f:
        header = '<?xml version="1.0" encoding="UTF-8"?>\n'
        f.write(header)
        size = len(header)
        depth = 0
        while size < TARGET_BYTES:
            open_tag = f'<level id="{depth}">\n'
            f.write(open_tag)
            size += len(open_tag)
            depth += 1
            budget = DEEP_FILL_PER_LEVEL
            while budget > 0 and size < TARGET_BYTES:
                f.write(filler_line)
                size += len(filler_line)
                budget -= len(filler_line)
        for _ in range(depth):
            f.write("</level>\n")
            size += len("</level>\n")
    print(f"wrote {path} ({os.path.getsize(path)} bytes, depth {depth})")


def article(i):
    return (
        f'  <article id="a{i}">\n'
        f"    <h1>Article {i}: a concatenated real-world-shaped page</h1>\n"
        f'    <p class="byline">By Author {i} &mdash; posted on 2026-11-30</p>\n'
        f"    <p>This paragraph stands in for real-world prose: a few "
        f"sentences of body text with <a href=\"/a/{i}\">a link</a>, "
        f"<em>emphasis</em>, and <strong>strong</strong> text, long enough "
        f"to be representative of an actual article body.</p>\n"
        f"    <ul>\n"
        f"      <li>First point about item {i}</li>\n"
        f"      <li>Second point, with <code>inline code</code></li>\n"
        f"      <li>Third point</li>\n"
        f"    </ul>\n"
        f"    <table>\n"
        f"      <tr><th>Key</th><th>Value</th></tr>\n"
        f'      <tr><td>id</td><td>{i}</td></tr>\n'
        f"    </table>\n"
        f"  </article>\n"
    )


def gen_html_concat(path):
    with open(path, "w") as f:
        header = (
            "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n"
            "<meta charset=\"utf-8\">\n<title>Concatenated pages</title>\n"
            "</head>\n<body>\n"
        )
        f.write(header)
        size = len(header)
        i = 0
        while size < TARGET_BYTES:
            chunk = article(i)
            f.write(chunk)
            size += len(chunk)
            i += 1
        f.write("</body>\n</html>\n")
    print(f"wrote {path} ({os.path.getsize(path)} bytes, {i} <article>s)")


def md_section(i):
    return (
        f"## Section {i}\n\n"
        f"This is a paragraph of realistic prose for section {i}, with "
        f"*emphasis*, **strong text**, and a [link](https://example.com/{i}) "
        f"to pad it out to a representative paragraph length.\n\n"
        f"- first point for section {i}\n"
        f"- second point\n"
        f"- third point\n\n"
        f"```\nfn section_{i}() {{\n    println!(\"section {i}\");\n}}\n```\n\n"
        f"> A blockquote remark about section {i}.\n\n"
    )


def gen_markdown_long(path):
    with open(path, "w") as f:
        header = "# Long document\n\n"
        f.write(header)
        size = len(header)
        i = 0
        while size < TARGET_BYTES:
            chunk = md_section(i)
            f.write(chunk)
            size += len(chunk)
            i += 1
    print(f"wrote {path} ({os.path.getsize(path)} bytes, {i} sections)")


def main():
    os.makedirs(OUT, exist_ok=True)
    gen_xml_flat(os.path.join(OUT, "xml-flat.xml"))
    gen_xml_deep(os.path.join(OUT, "xml-deep.xml"))
    gen_html_concat(os.path.join(OUT, "html-concat.html"))
    gen_markdown_long(os.path.join(OUT, "markdown-long.md"))


if __name__ == "__main__":
    main()
