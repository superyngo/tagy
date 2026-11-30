# Spike corpora

Not committed: licences, size. `fetch.sh` downloads them into this directory (gitignored except
this file and the script).

| Format | Source | Target path |
|---|---|---|
| XML | W3C XML Conformance Test Suite | `xml/` |
| HTML | html5lib-tests tree-construction (pinned commit `9329e64`: upstream moved these tests to web-platform-tests afterwards) | `html/` |
| Markdown | CommonMark spec examples | `markdown/` |
| Schemas | XHTML 1.0 Strict DTD, DocBook 4.5 DTD | `schema/` |

`gen-10mb.sh` generates 10 MB timing fixtures into `10mb/` (not downloaded): `xml-flat.xml` (wide
nesting), `xml-deep.xml` (a single nested chain), `html-concat.html` (one article repeated as if
concatenated from several pages), `markdown-long.md` (long realistic prose). Used by
`spike/parse/src/bin/edit_pipeline.rs` (step 5) and `spike/bench` (step 6, native + web load
timings).
