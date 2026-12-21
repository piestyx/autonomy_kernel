"""Vector primitives in logical display pixels."""
from math import pi, tau
import cairo

BLACK, BG, PANEL, LIFT, LINE = 0x10151B, 0x13191F, 0x1C242C, 0x293641, 0x36434D
WHITE, PALE, SUB = 0xFFF6E5, 0xDFE5E6, 0xA5B4BE
MINT, GOLD, RED, BLUE = 0x65E1BE, 0xFFBD63, 0xFF806B, 0x82CCFF


def ink(c, rgb, alpha=1):
    c.set_source_rgba((rgb >> 16) / 255, (rgb >> 8 & 255) / 255, (rgb & 255) / 255, alpha)


def rect(c, x, y, w, h, colour, r=0, alpha=1):
    ink(c, colour, alpha)
    if r:
        r = min(w/2, h/2, r)
        c.new_sub_path()
        for i, (cx, cy) in enumerate(((x+w-r, y+r), (x+w-r, y+h-r), (x+r, y+h-r), (x+r, y+r))):
            c.arc(cx, cy, r, (i-1)*pi/2, i*pi/2)
        c.close_path()
    else:
        c.rectangle(x, y, w, h)
    c.fill()


def line(c, colour, width, *points, alpha=1):
    ink(c, colour, alpha)
    c.new_path()
    c.set_line_width(width)
    for p in points:
        c.line_to(*p)
    c.stroke()


def dot(c, x, y, r, colour, alpha=1):
    ink(c, colour, alpha)
    c.new_path()
    c.arc(x, y, r, 0, tau)
    c.fill()


def label(c, x, y, text, size=14, colour=WHITE, bold=False, align="left", mono=False, limit=None):
    c.save()
    c.select_font_face("DejaVu Sans Mono" if mono else "Ubuntu", cairo.FONT_SLANT_NORMAL,
                       cairo.FONT_WEIGHT_BOLD if bold else cairo.FONT_WEIGHT_NORMAL)
    c.set_font_size(size)
    width = c.text_extents(text).x_advance
    if limit and width > limit:
        text = text.rstrip()
        while text and c.text_extents(text + "…").x_advance > limit:
            text = text[:-1]
        text += "…"
        width = c.text_extents(text).x_advance
    x -= {"left": 0, "centre": .5, "right": 1}[align] * width
    ink(c, colour)
    c.move_to(x, y)
    c.show_text(text)
    c.restore()
