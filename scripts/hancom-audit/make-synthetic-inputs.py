"""Rebuild the N041 two-font HWPX seed from the versioned native test fixture."""

import argparse
from pathlib import Path
from xml.dom import minidom
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile, ZipInfo


HP = "http://www.hancom.co.kr/hwpml/2011/paragraph"


def children(parent, name=None):
    return [item for item in parent.childNodes if item.nodeType == item.ELEMENT_NODE
            and (name is None or item.localName == name)]


def text_run(doc, text, style="0"):
    run = doc.createElementNS(HP, "hp:run")
    run.setAttribute("charPrIDRef", style)
    node = doc.createElementNS(HP, "hp:t")
    node.appendChild(doc.createTextNode(text))
    run.appendChild(node)
    return run


def paragraph(template, *runs):
    result = template.cloneNode(deep=False)
    for run in runs:
        result.appendChild(run)
    return result


def explicit_fonts(doc):
    section = doc.documentElement
    base = children(section, "p")[0]
    first = children(base, "run")[0].cloneNode(deep=True)
    for node in children(first, "t"):
        first.removeChild(node)
    result = paragraph(base, first, text_run(doc, "감사 바탕 Batang"), text_run(doc, "감사 돋움 Dotum", "1"))
    return [result], "감사 바탕 Batang감사 돋움 Dotum"


def make(source, path):
    with ZipFile(source) as old:
        doc = minidom.parseString(old.read("Contents/section0.xml"))
        paragraphs, preview = explicit_fonts(doc)
        root = doc.documentElement
        for old_paragraph in children(root):
            root.removeChild(old_paragraph)
        for i, item in enumerate(paragraphs):
            item.setAttribute("id", str(i))
            root.appendChild(item)
        overrides = {"Contents/section0.xml": doc.toxml(encoding="utf-8"),
                     "Preview/PrvText.txt": preview.encode("utf-8")}
        with ZipFile(path, "w") as new:
            for name in old.namelist():
                # The old thumbnail belongs to the seed document.
                if name == "Preview/PrvImage.png":
                    continue
                item = ZipInfo(name, date_time=(2000, 1, 1, 0, 0, 0))
                item.create_system = 0
                item.compress_type = ZIP_STORED if name == "mimetype" else ZIP_DEFLATED
                new.writestr(item, overrides[name] if name in overrides else old.read(name))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    base = args.repo / "apps/editor-native/tests/fixtures"
    make(base / "win32-input-field.hwpx", args.out / "explicit-fonts.hwpx")
