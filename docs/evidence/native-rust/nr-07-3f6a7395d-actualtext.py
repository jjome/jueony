from pathlib import Path
import sys

from PIL import Image, ImageChops
from pypdf import PdfReader
import pdfplumber

root = Path(sys.argv[1])
for label in ("control", "actualtext"):
    path = root / f"{label}.pdf"
    reader = PdfReader(path)
    assert len(reader.pages) == 1
    contents = reader.pages[0].get_contents().get_data()
    assert (b"/ActualText" in contents) == (label == "actualtext")
    raw = reader.pages[0].extract_text()
    with pdfplumber.open(path) as pdf:
        page = pdf.pages[0]
        assert page.hyperlinks[0]["uri"] == "https://example.invalid/proof"
        grouped = page.extract_text()
        print(label, "pypdf", repr(raw), "pdfplumber", repr(grouped))
        print("exact counts", raw.count("ABC"), grouped.count("ABC"))
        print("ink positions", [(c["text"], round(c["x0"], 2), round(c["top"], 2)) for c in page.chars])
with Image.open(root / "control.png") as control, Image.open(root / "actualtext.png") as actual:
    a, b = control.convert("RGB"), actual.convert("RGB")
    assert a.getextrema() != ((255, 255),) * 3
    assert ImageChops.difference(a, b).getbbox() is None
    print("Poppler 360dpi crop: identical, nonempty ink")
