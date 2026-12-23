#!/usr/bin/env python3
"""Make a shop theme for app/src/lib/styles/themes.css from a few colors.

A theme needs a value for every color token. You choose the main ones; the
shades between them (borders, hover, charts, …) are mixed from those, the same
way for every theme. It also checks the contrast (WCAG AA) and prints what's
too low.

    tools/gen_theme.py ocean dark 0a1820 12303c dff1f4 93bcc6 45c8d8

The colors: background, cards, text, muted text, accent. Paste the result into
themes.css, add the theme to shop.json and its name and description to en.json
and nl.json.
"""

import sys

DARK_STATUS = {
    "status-done": "#4caf7a", "status-done-text": "#7fcf9f",
    "status-behind": "#e05d5d", "status-behind-text": "#ef8a8a",
    "status-partial": "#e0a050", "status-planned": "#7a8699", "text-cancelled": "#ef8a8a",
}
LIGHT_STATUS = {
    "status-done": "#2f8a57", "status-done-text": "#1f6840",
    "status-behind": "#c23f3f", "status-behind-text": "#a33030",
    "status-partial": "#96600f", "status-planned": "#6b7688", "text-cancelled": "#a33030",
}


def rgb(color):
    color = color.lstrip("#")
    return [int(color[i : i + 2], 16) for i in (0, 2, 4)]


def mix(a, b, share):
    """`a` with this share of `b` in it."""
    return "#" + "".join(f"{round(x + (y - x) * share):02x}" for x, y in zip(rgb(a), rgb(b)))


def contrast(a, b):
    def light(color):
        parts = [c / 255 for c in rgb(color)]
        parts = [c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4 for c in parts]
        return 0.2126 * parts[0] + 0.7152 * parts[1] + 0.0722 * parts[2]

    high, low = sorted((light(a), light(b)), reverse=True)
    return (high + 0.05) / (low + 0.05)


def theme(dark, bg, cards, text, muted, accent):
    # On dark, shades start from the cards; on light, from the window.
    base = cards if dark else bg
    tokens = {
        "bg": bg,
        "surface-1": mix(bg, cards, 0.5) if dark else cards,
        "surface-2": cards if dark else mix(bg, cards, 0.4),
        "surface-hover": mix(base, text, 0.04),
        "surface-active": mix(base, accent, 0.12 if dark else 0.15),
        "border": mix(base, text, 0.05 if dark else 0.09),
        "border-strong": mix(base, text, 0.12 if dark else 0.18),
        "border-dashed": mix(base, text, 0.22 if dark else 0.30),
        "grid-line": mix(base, text, 0.03) if dark else mix(cards, text, 0.08),
        "today-column": "rgb(255 255 255 / 0.03)" if dark else "rgb(0 0 0 / 0.03)",
        "pill": mix(base, text, 0.08),
        "tag": mix(base, text, 0.10),
        "cancelled-surface": mix(bg, cards, 0.6) if dark else mix(bg, text, 0.03),
        "session-surface": mix(base, accent, 0.06 if dark else 0.08),
        "session-live-surface": mix(base, accent, 0.12 if dark else 0.15),
        "session-border": mix(base, accent, 0.35 if dark else 0.40),
        "kbd": "rgb(0 0 0 / 0.18)" if dark else "rgb(0 0 0 / 0.12)",
        "overlay": "rgb({} {} {} / 0.6)".format(*rgb(bg)),
        "text": text,
        "text-muted": muted,
        "text-faint": mix(muted, bg, 0.12 if dark else 0.06),
        "text-done": mix(muted, bg, 0.03),
        "text-ignored": mix(muted, bg, 0.05),
        "text-none": mix(bg, muted, 0.45),
        "control": accent,
        "control-hover": mix(accent, "#ffffff", 0.3) if dark else mix(accent, "#000000", 0.15),
        "control-text": bg if dark else "#ffffff",
        "status-active": accent,
        "chart-bar": mix(bg, accent, 0.75),
        "chart-bar-current": mix(bg, accent, 0.45),
        "chart-plan": mix(base, text, 0.08),
        "chart-plan-border": mix(base, text, 0.28),
        "chart-plan-line": text,
        "chart-axis": mix(base, text, 0.20),
    }
    tokens.update(DARK_STATUS if dark else LIGHT_STATUS)

    surfaces = ["bg", "surface-1", "surface-2", "surface-active", "session-live-surface"]
    needed = {name: 4.5 for name in ("text", "text-muted", "text-faint", "text-done", "status-done-text", "status-behind-text")}
    needed.update({name: 3 for name in ("status-done", "status-behind", "status-partial", "control")})
    for name, least in needed.items():
        for surface in surfaces:
            # The faintest text is never on a selected or running block.
            if name in ("text-faint", "text-done") and surface in surfaces[3:]:
                continue
            found = contrast(tokens[name], tokens[surface])
            if found < least:
                print(f"too low: {name} on {surface} is {found:.2f}, needs {least}", file=sys.stderr)
    found = contrast(tokens["control-text"], tokens["control"])
    if found < 4.5:
        print(f"too low: control-text on control is {found:.2f}", file=sys.stderr)
    return tokens


if __name__ == "__main__":
    if len(sys.argv) != 8 or sys.argv[2] not in ("dark", "light"):
        sys.exit(__doc__)
    name, kind, *colors = sys.argv[1:]
    print(f'[data-theme="{name}"] {{\n  color-scheme: {kind};')
    for token, value in theme(kind == "dark", *("#" + c.lstrip("#") for c in colors)).items():
        print(f"  --{token}: {value};")
    print("}")
