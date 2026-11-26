"""Verify text extraction differences in the existing isolated PDF fitting proof."""
from pathlib import Path
import sys

import pdfplumber
from pypdf import PdfReader


root = Path(sys.argv[1])
expected = "가😀기존나다"
for extension in ("hwp", "hwpx"):
    for variant in ("", ".fit", ".uniform-baseline", ".uniform-center"):
        path = root / f"{extension}{variant}.pdf"
        reader = PdfReader(path)
        assert len(reader.pages) == 1
        raw = reader.pages[0].extract_text()
        with pdfplumber.open(path) as pdf:
            page = pdf.pages[0]
            assert (page.width, page.height) == (595.28, 841.86)
            grouped = page.extract_text()
            following = next(char for char in page.chars if char["text"] == "기")
            assert round(following["x0"], 2) == 99.76
        if variant == ".uniform-baseline":
            assert raw == expected and grouped != expected
        elif variant == ".uniform-center":
            assert raw != expected and grouped == expected
        else:
            assert raw == grouped == expected
        print(path.name, "pypdf", repr(raw), "pdfplumber", repr(grouped))
