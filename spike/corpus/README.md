# Spike corpora

Not committed: licences, size. `fetch.sh` downloads them into this directory (gitignored except
this file and the script).

| Format | Source | Target path |
|---|---|---|
| XML | W3C XML Conformance Test Suite | `xml/` |
| HTML | html5lib-tests tree-construction (pinned commit `9329e64`: upstream moved these tests to web-platform-tests afterwards) | `html/` |
| Markdown | CommonMark spec examples | `markdown/` |
| Schemas | XHTML 1.0 Strict DTD, DocBook 4.5 DTD | `schema/` |

`gen-10mb.sh` generates 10 MB timing fixtures into `10mb/` (not downloaded). So far: `xml-flat.xml`
(step 5, wide not deep nesting). Step 6 adds the remaining variants (deep XML, real-world HTML
concatenated, long Markdown).
