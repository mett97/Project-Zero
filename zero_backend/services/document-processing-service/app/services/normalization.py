from __future__ import annotations

import html
import re
import unicodedata


def normalize_text(text: str) -> str:
    normalized = html.unescape(text or "")
    normalized = unicodedata.normalize("NFKC", normalized)
    normalized = normalized.replace("\r\n", "\n").replace("\r", "\n")
    normalized = normalized.replace("\u00A0", " ")
    normalized = "".join(
        character
        for character in normalized
        if character == "\n" or character == "\t" or ord(character) >= 32
    )

    lines = [
        re.sub(r"[ \t]+", " ", line).strip()
        for line in normalized.split("\n")
    ]

    output_lines: list[str] = []
    last_blank = False
    for line in lines:
        if not line:
            if not last_blank and output_lines:
                output_lines.append("")
            last_blank = True
            continue

        output_lines.append(line)
        last_blank = False

    return "\n".join(output_lines).strip()
