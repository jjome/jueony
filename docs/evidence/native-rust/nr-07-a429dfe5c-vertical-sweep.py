from pathlib import Path
import sys
from pypdf import PdfReader
import pdfplumber

root = Path(sys.argv[1])
expected = "가😀기존나다"
for fmt in ("hwp", "hwpx"):
    for pct in (0,10,20,30,40,42,43,44,45,46,47,48,50):
        file = root / f"{fmt}.{pct:02}.pdf"
        raw = PdfReader(file).pages[0].extract_text()
        with pdfplumber.open(file) as pdf:
            page = pdf.pages[0]
            grouped = page.extract_text()
            emoji = next(c for c in page.chars if c["text"] == "😀")
            following = next(c for c in page.chars if c["text"] == "기")
            assert (page.width, page.height) == (595.28, 841.86)
            assert round(emoji["x1"], 2) == round(following["x0"], 2) == 99.76
            print(fmt, pct, round(emoji["top"], 3), raw == expected, grouped == expected,
                  repr(raw), repr(grouped))
