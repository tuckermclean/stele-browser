#!/usr/bin/env python3
"""Score local, same-input captures. Requires Pillow on the lab host only."""

from collections import Counter
import csv
import json
from pathlib import Path
import re
from statistics import mean
import sys

from PIL import Image, ImageChops, ImageStat


def tiles(path):
    with Image.open(path) as image:
        if image.size != (800, 600):
            raise ValueError(f"{path}: expected the 800×600 first viewport")
        return image.convert("RGB").resize((20, 15), Image.Resampling.BOX)


def terms(text):
    return Counter(re.findall(r"[a-z0-9]{2,}", text.lower()))


def compare(folder, version, reference):

    # DOMSnapshot text-run bounds are document coordinates at scroll origin.
    visible = terms(" ".join(
        text for text, x, y, width, _ in reference["lines"]
        if 0 <= y < 600 and x < 800 and x + width > 0
    ))
    rendered = terms((folder / f"{version}.text").read_text(errors="replace"))
    recall = 100 * sum((visible & rendered).values()) / sum(visible.values()) if visible else None
    delta = ImageChops.difference(tiles(folder / "chrome.png"), tiles(folder / f"{version}.png"))
    reference_h1 = [rect for tag, rect, style in reference["info"] if tag == "H1"]
    boxes = (folder / f"{version}.boxes").read_text(errors="replace").splitlines()
    heading = [row[6] for row in (line.split("\t") for line in boxes)
               if len(row) >= 8 and row[1] == "h1"]
    widths = ""
    if len(heading) == len(reference_h1) == 1 and reference_h1[0][2] >= 100:
        widths = f"{reference_h1[0][2]:.0f}/{float(heading[0]):.0f}"
    return (round(mean(ImageStat.Stat(delta).mean), 2),
            round(recall, 2) if recall is not None else "", widths)


def main(root):
    writer = csv.writer(sys.stdout)
    writer.writerow(["rank", "before_error", "before_recall", "before_h1",
                     "after_error", "after_recall", "after_h1"])
    for record in sorted(root.glob("[0-9]*/chrome.json"), key=lambda p: int(p.parent.name)):
        folder = record.parent
        reference = json.loads(record.read_text())
        writer.writerow([folder.name, *compare(folder, "control", reference),
                         *compare(folder, "revised", reference)])


if __name__ == "__main__":
    main(Path(sys.argv[1]))
