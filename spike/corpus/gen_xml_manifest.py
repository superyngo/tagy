#!/usr/bin/env python3
"""Builds xml/manifest.json for the W3C XML Conformance Test Suite subset used
by the O4 spike's xml-conformance harness. Run by fetch.sh after download;
not committed (derived corpus data, like the rest of xml/).

Scope: the primary non-namespace, non-XML-1.1, non-errata catalogs (Sun,
James Clark XMLTEST, IBM, OASIS/NIST, Fuji Xerox Japanese). Namespace and
XML 1.1 conformance are out of scope for this spike.
"""
import json
import os
import re
import sys

ROOT = os.path.join(os.path.dirname(__file__), "xml", "xmlconf", "xmlconf")
CATALOGS = [
    "sun/sun-valid.xml", "sun/sun-invalid.xml", "sun/sun-not-wf.xml",
    "xmltest/xmltest.xml",
    "ibm/ibm_oasis_valid.xml", "ibm/ibm_oasis_invalid.xml", "ibm/ibm_oasis_not-wf.xml",
    "oasis/oasis.xml",
    "japanese/japanese.xml",
]

TEST_RE = re.compile(r"<TEST\b([^>]*)>", re.S)
ATTR_RE = re.compile(r'''(\w+)\s*=\s*(?:"([^"]*)"|'([^']*)')''')


def main():
    manifest = []
    for cat in CATALOGS:
        path = os.path.join(ROOT, cat)
        base = os.path.dirname(path)
        text = open(path, encoding="utf-8", errors="replace").read()
        for m in TEST_RE.finditer(text):
            attrs = {}
            for am in ATTR_RE.finditer(m.group(1)):
                attrs[am.group(1)] = am.group(2) if am.group(2) is not None else am.group(3)
            uri = attrs.get("URI") or attrs.get("uri")
            typ = attrs.get("TYPE") or attrs.get("type")
            if not uri or not typ:
                continue
            fpath = os.path.normpath(os.path.join(base, uri))
            if not os.path.isfile(fpath):
                continue
            manifest.append({"path": os.path.relpath(fpath, ROOT), "type": typ})

    out = os.path.join(os.path.dirname(__file__), "xml", "manifest.json")
    with open(out, "w") as f:
        json.dump(manifest, f, indent=1)
    print(f"wrote {len(manifest)} entries to {out}", file=sys.stderr)


if __name__ == "__main__":
    main()
