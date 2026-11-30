#!/usr/bin/env bash
# Downloads spike corpora for the O4 plan (docs/plan/2026-11-30-o4-spike.md).
# Populates xml/, html/, markdown/, schema/ under this directory (all gitignored).
set -euo pipefail
cd "$(dirname "$0")"
dl=_dl
mkdir -p "$dl" xml html markdown schema

echo "== W3C XML Conformance Test Suite =="
curl -sSL --max-time 60 -o "$dl/xmlts.tar.gz" https://www.w3.org/XML/Test/xmlts20080827.tar.gz
rm -rf xml/xmlconf && mkdir -p xml/xmlconf
tar -xzf "$dl/xmlts.tar.gz" -C xml/xmlconf

echo "== XML conformance manifest (xml/manifest.json, used by the xml-conformance harness) =="
python3 "$(dirname "$0")/gen_xml_manifest.py"

echo "== html5lib-tests tree-construction (pinned: upstream moved these to wpt, =="
echo "   so we pin the last commit before removal, 9329e64) =="
rm -rf "$dl/h5l"
git clone -q --filter=blob:none --no-checkout https://github.com/html5lib/html5lib-tests.git "$dl/h5l"
git -C "$dl/h5l" sparse-checkout set tree-construction
git -C "$dl/h5l" checkout -q 9329e64694e7835d0dcff9811e22856ef6ad16f9
rm -rf html/tree-construction && mkdir -p html/tree-construction
cp "$dl/h5l/tree-construction"/*.dat html/tree-construction/

echo "== CommonMark spec examples =="
curl -sSL --max-time 30 -o markdown/spec.json https://spec.commonmark.org/0.31.2/spec.json

echo "== XHTML 1.0 Strict DTD (+ its 3 character-entity modules) =="
curl -sSL --max-time 30 -o schema/xhtml1-strict.dtd https://www.w3.org/TR/xhtml1/DTD/xhtml1-strict.dtd
for ent in xhtml-lat1 xhtml-symbol xhtml-special; do
  curl -sSL --max-time 30 -o "schema/$ent.ent" "https://www.w3.org/TR/xhtml1/DTD/$ent.ent"
done

echo "== DocBook 4.5 DTD =="
curl -sSL --max-time 60 -o "$dl/docbook-xml-4.5.zip" https://archive.docbook.org/xml/4.5/docbook-xml-4.5.zip
rm -rf schema/docbook-4.5 && mkdir -p schema/docbook-4.5
(cd schema/docbook-4.5 && unzip -q "../../$dl/docbook-xml-4.5.zip")

rm -rf "$dl"
echo "done"
