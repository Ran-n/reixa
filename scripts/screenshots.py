#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/23 21:48:26.484839
Revised: 2026/12/23 21:48:26.484839

Makes the README's picture from the ones the tests draw: one SVG that follows the reader's light or dark look.
"""

import base64
import pathlib
import struct

ROOT = pathlib.Path(__file__).resolve().parent.parent


def main() -> None:
    pictures = {look: (ROOT / "target" / "pictures" / f"{look}.png").read_bytes() for look in ("light", "dark")}
    width, height = struct.unpack(">II", pictures["light"][16:24])
    images = "".join(
        f'<image class="{look}" width="{width}" height="{height}" '
        f'href="data:image/png;base64,{base64.b64encode(data).decode()}"/>'
        for look, data in pictures.items()
    )
    style = ".dark{display:none}@media(prefers-color-scheme:dark){.dark{display:inline}.light{display:none}}"
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}"><style>{style}</style>{images}</svg>\n'
    (ROOT / "assets" / "screenshots" / "window.svg").write_text(svg, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
