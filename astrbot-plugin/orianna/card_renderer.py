"""Ligne Claire (法比清线漫画风) HTML -> 2x PNG card renderer for Orianna AstrBot plugin."""
from __future__ import annotations

import asyncio
import html
import logging
import math
import os
import re
from collections import Counter
from datetime import datetime
from pathlib import Path
from typing import Any, Callable
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError

from .lol_zh_cn import (
    augment_tier_label_zh,
    champion_info,
    fmt_duration_zh,
    fmt_elapsed_zh,
    fmt_num_zh,
    live_state_zh,
    localize_player_name,
    multikill_zh,
    position_zh,
    queue_zh,
    resolve_category_zh,
    role_label_zh,
)

logger = logging.getLogger(__name__)

_SHANGHAI_TZ = "Asia/Shanghai"
_DEFAULT_THEME = "paper"

try:
    from data.bot_services.browser import render_html as _bot_render_html
except Exception:
    _bot_render_html = None

_CLASSIC_RUNTIME = Path("/AstrBot/data/plugin_data/system_status/classic-runtime-v1")


def resolve_theme(theme: str | None) -> str:
    val = str(theme or "").strip().lower()
    if val in {"night", "dark"}:
        return "night"
    return "paper"


def _palette(theme: str | None = _DEFAULT_THEME) -> dict[str, str]:
    mode = resolve_theme(theme)
    if mode == "night":
        return {
            "mode": "night",
            "paper": "#16202D",
            "paper_dot": "#26364B",
            "panel": "#1E2B3C",
            "panel_alt": "#263549",
            "caption_bg": "#32455E",
            "caption_fg": "#F2C96B",
            "ink": "#EFE5D1",
            "shadow": "#090E15",
            "text": "#F6EFE1",
            "muted": "#A9B6C6",
            "rule": "#384B63",
            "cobalt": "#4B8EC2",
            "cobalt_soft": "#243C54",
            "vermilion": "#DC6551",
            "vermilion_soft": "#4A2A2D",
            "viridian": "#48A67D",
            "viridian_soft": "#213E36",
            "ochre": "#E4B143",
            "ochre_soft": "#463C24",
            "teal": "#45A3A3",
            "teal_soft": "#203D42",
            "plum": "#A676B8",
            "plum_soft": "#3B2D47",
            "on_solid": "#111822",
            "row_hl": "#2D3B4F",
            "bar_track": "#131C28",
        }
    return {
        "mode": "paper",
        "paper": "#EFE7D6",
        "paper_dot": "#C7BDA8",
        "panel": "#FBF7EE",
        "panel_alt": "#F2E9D7",
        "caption_bg": "#F7E3A8",
        "caption_fg": "#1C1A17",
        "ink": "#1C1A17",
        "shadow": "#1C1A17",
        "text": "#1C1A17",
        "muted": "#5E5649",
        "rule": "#CFC4AE",
        "cobalt": "#2D6693",
        "cobalt_soft": "#D9E8F3",
        "vermilion": "#C94832",
        "vermilion_soft": "#F7DBD4",
        "viridian": "#2D7D5B",
        "viridian_soft": "#D4ECDF",
        "ochre": "#D89624",
        "ochre_soft": "#F8E8B8",
        "teal": "#2B7A7B",
        "teal_soft": "#D3EAE9",
        "plum": "#7A4C8A",
        "plum_soft": "#EBDDF0",
        "on_solid": "#FBF7EE",
        "row_hl": "#FBF0CF",
        "bar_track": "#E7DEC9",
    }


def _esc(val: Any) -> str:
    return (
        html.escape(str(val if val is not None else ""), quote=True)
        .replace("{", "&#123;")
        .replace("}", "&#125;")
    )


def _fmt_time(ts_ms: Any) -> str:
    try:
        val = float(ts_ms)
        if val > 1e12:
            val /= 1000.0
        if val <= 0:
            return ""
        tz = ZoneInfo(_SHANGHAI_TZ)
        return datetime.fromtimestamp(val, tz=tz).strftime("%m-%d %H:%M")
    except (TypeError, ValueError, ZoneInfoNotFoundError):
        return ""


def _fmt_week_stamp() -> str:
    try:
        now = datetime.now(ZoneInfo(_SHANGHAI_TZ))
        iso = now.isocalendar()
        return f"{iso.year} · 第{iso.week:02d}周"
    except Exception:
        return "本周战报"


# ---------------------------------------------------------------------------
# Hand-inked Ligne Claire Inline SVG Emblems (uniform ink stroke, flat fills)
# ---------------------------------------------------------------------------

def _svg_orianna_crest(pal: dict[str, str], size: int = 44) -> str:
    ink = pal["ink"]
    return (
        f'<svg width="{size}" height="{size}" viewBox="0 0 48 48" fill="none" xmlns="http://www.w3.org/2000/svg">'
        f'<rect x="3" y="3" width="42" height="42" rx="8" fill="{pal["ochre_soft"]}" stroke="{ink}" stroke-width="2.2"/>'
        f'<circle cx="24" cy="24" r="13" fill="{pal["cobalt_soft"]}" stroke="{ink}" stroke-width="2"/>'
        f'<circle cx="24" cy="24" r="6.5" fill="{pal["ochre"]}" stroke="{ink}" stroke-width="2"/>'
        f'<circle cx="24" cy="24" r="2.2" fill="{pal["panel"]}" stroke="{ink}" stroke-width="1.6"/>'
        f'<path d="M24 6V11M24 37V42M6 24H11M37 24H42M11.3 11.3L14.8 14.8M33.2 33.2L36.7 36.7M36.7 11.3L33.2 14.8M14.8 33.2L11.3 36.7" '
        f'stroke="{ink}" stroke-width="2.2" stroke-linecap="round"/>'
        "</svg>"
    )


def _svg_role_badge(role: str, pal: dict[str, str], size: int = 30) -> str:
    ink = pal["ink"]
    r = (role or "fighter").lower()
    if r == "mage":
        bg, fg = pal["cobalt_soft"], pal["cobalt"]
        glyph = f'<path d="M16 5L19 13L27 16L19 19L16 27L13 19L5 16L13 13Z" fill="{fg}" stroke="{ink}" stroke-width="1.8" stroke-linejoin="round"/>'
    elif r == "assassin":
        bg, fg = pal["plum_soft"], pal["plum"]
        glyph = (
            f'<path d="M7 24L22 9L25 7L23 10L11 22" fill="{fg}" stroke="{ink}" stroke-width="1.8" stroke-linejoin="round"/>'
            f'<path d="M10 17L15 22M8 24L11 21" stroke="{ink}" stroke-width="2" stroke-linecap="round"/>'
            f'<path d="M25 24L18 17" stroke="{ink}" stroke-width="1.8" stroke-linecap="round"/>'
        )
    elif r == "marksman":
        bg, fg = pal["ochre_soft"], pal["ochre"]
        glyph = (
            f'<circle cx="16" cy="16" r="8.5" fill="{fg}" stroke="{ink}" stroke-width="1.8"/>'
            f'<circle cx="16" cy="16" r="3.2" fill="{pal["panel"]}" stroke="{ink}" stroke-width="1.6"/>'
            f'<path d="M16 4V8M16 24V28M4 16H8M24 16H28" stroke="{ink}" stroke-width="1.8" stroke-linecap="round"/>'
        )
    elif r == "tank":
        bg, fg = pal["cobalt_soft"], pal["cobalt"]
        glyph = (
            f'<path d="M16 5L25 8.5V15.5C25 21 21.2 24.8 16 27C10.8 24.8 7 21 7 15.5V8.5L16 5Z" '
            f'fill="{fg}" stroke="{ink}" stroke-width="1.8" stroke-linejoin="round"/>'
            f'<path d="M16 9V22.5M10.5 14H21.5" stroke="{pal["panel"]}" stroke-width="1.7" stroke-linecap="round"/>'
        )
    elif r == "support":
        bg, fg = pal["teal_soft"], pal["teal"]
        glyph = (
            f'<path d="M13 6H19V13H26V19H19V26H13V19H6V13H13V6Z" '
            f'fill="{fg}" stroke="{ink}" stroke-width="1.8" stroke-linejoin="round"/>'
        )
    else:  # fighter
        bg, fg = pal["vermilion_soft"], pal["vermilion"]
        glyph = (
            f'<path d="M8 24L22 7L24 9L11 24Z" fill="{fg}" stroke="{ink}" stroke-width="1.7" stroke-linejoin="round"/>'
            f'<path d="M24 24L10 7L8 9L21 24Z" fill="{pal["ochre"]}" stroke="{ink}" stroke-width="1.7" stroke-linejoin="round"/>'
            f'<path d="M7 22L11 25M25 22L21 25" stroke="{ink}" stroke-width="2" stroke-linecap="round"/>'
        )
    return (
        f'<svg class="role-svg" width="{size}" height="{size}" viewBox="0 0 32 32" fill="none" xmlns="http://www.w3.org/2000/svg">'
        f'<rect x="1.5" y="1.5" width="29" height="29" rx="6" fill="{bg}" stroke="{ink}" stroke-width="1.8"/>'
        f"{glyph}"
        "</svg>"
    )


def _svg_award_icon(kind: str, pal: dict[str, str]) -> str:
    ink = pal["ink"]
    if kind == "grinder":
        inner = (
            f'<path d="M8 6H24V9L18 16L24 23V26H8V23L14 16L8 9V6Z" fill="{pal["cobalt_soft"]}" stroke="{ink}" stroke-width="1.8" stroke-linejoin="round"/>'
            f'<path d="M11 23H21L16 18L11 23Z" fill="{pal["cobalt"]}"/>'
            f'<path d="M6 6H26M6 26H26" stroke="{ink}" stroke-width="2" stroke-linecap="round"/>'
        )
    elif kind == "mvp":
        inner = (
            f'<path d="M5 23L7.5 10L13 15.5L16 7.5L19 15.5L24.5 10L27 23H5Z" fill="{pal["ochre"]}" stroke="{ink}" stroke-width="1.8" stroke-linejoin="round"/>'
            f'<rect x="6" y="23" width="20" height="3.5" rx="1" fill="{pal["ochre_soft"]}" stroke="{ink}" stroke-width="1.8"/>'
        )
    elif kind == "carry":
        inner = (
            f'<path d="M16 5C20 10.5 24 13.5 24 19C24 23.4 20.4 27 16 27C11.6 27 8 23.4 8 19C8 14.8 10.5 12 12.2 10.2C12.2 12.8 13.5 14 14.5 14C13.5 10.5 14.5 7.5 16 5Z" '
            f'fill="{pal["vermilion"]}" stroke="{ink}" stroke-width="1.8" stroke-linejoin="round"/>'
            f'<path d="M16 15C18 17.5 19.2 19.2 19.2 21.2C19.2 23 17.8 24.4 16 24.4C14.2 24.4 12.8 23 12.8 21.2C12.8 19.2 14.2 17.4 16 15Z" '
            f'fill="{pal["ochre"]}" stroke="{ink}" stroke-width="1.5"/>'
        )
    else:  # feeder
        inner = (
            f'<path d="M9 26V14C9 9.6 12.1 6.5 16 6.5C19.9 6.5 23 9.6 23 14V26H9Z" fill="{pal["vermilion_soft"]}" stroke="{ink}" stroke-width="1.8" stroke-linejoin="round"/>'
            f'<path d="M16 11.5V19.5M12.5 15H19.5M6 26H26" stroke="{ink}" stroke-width="2" stroke-linecap="round"/>'
        )
    return (
        '<svg width="26" height="26" viewBox="0 0 32 32" fill="none" xmlns="http://www.w3.org/2000/svg">'
        f"{inner}"
        "</svg>"
    )


def _svg_synergy_crest(pal: dict[str, str]) -> str:
    ink = pal["ink"]
    return (
        '<svg width="44" height="44" viewBox="0 0 48 48" fill="none" xmlns="http://www.w3.org/2000/svg">'
        f'<rect x="3" y="3" width="42" height="42" rx="8" fill="{pal["viridian_soft"]}" stroke="{ink}" stroke-width="2.2"/>'
        f'<circle cx="19" cy="24" r="9.5" fill="{pal["cobalt_soft"]}" stroke="{ink}" stroke-width="2"/>'
        f'<circle cx="29" cy="24" r="9.5" fill="{pal["ochre_soft"]}" fill-opacity="0.88" stroke="{ink}" stroke-width="2"/>'
        f'<circle cx="24" cy="24" r="3.5" fill="{pal["viridian"]}" stroke="{ink}" stroke-width="1.8"/>'
        "</svg>"
    )


def _svg_gazette_crest(pal: dict[str, str]) -> str:
    ink = pal["ink"]
    return (
        '<svg width="44" height="44" viewBox="0 0 48 48" fill="none" xmlns="http://www.w3.org/2000/svg">'
        f'<rect x="3" y="3" width="42" height="42" rx="8" fill="{pal["vermilion_soft"]}" stroke="{ink}" stroke-width="2.2"/>'
        f'<path d="M15 11H33V20C33 25 29 29 24 29C19 29 15 25 15 20V11Z" fill="{pal["ochre"]}" stroke="{ink}" stroke-width="2" stroke-linejoin="round"/>'
        f'<path d="M15 14H10V18C10 21 12.2 22.8 15 22.8M33 14H38V18C38 21 35.8 22.8 33 22.8" stroke="{ink}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>'
        f'<path d="M24 29V35M17 36H31" stroke="{ink}" stroke-width="2.2" stroke-linecap="round"/>'
        "</svg>"
    )


def _svg_radar_crest(pal: dict[str, str]) -> str:
    ink = pal["ink"]
    return (
        '<svg width="44" height="44" viewBox="0 0 48 48" fill="none" xmlns="http://www.w3.org/2000/svg">'
        f'<rect x="3" y="3" width="42" height="42" rx="8" fill="{pal["cobalt_soft"]}" stroke="{ink}" stroke-width="2.2"/>'
        f'<polygon points="24,8 37,16 37,32 24,40 11,32 11,16" fill="{pal["panel"]}" stroke="{ink}" stroke-width="2" stroke-linejoin="round"/>'
        f'<polygon points="24,13 33,19 31,30 24,34 15,28 16,18" fill="{pal["ochre"]}" fill-opacity="0.72" stroke="{ink}" stroke-width="1.8" stroke-linejoin="round"/>'
        f'<circle cx="24" cy="24" r="2.2" fill="{ink}"/>'
        "</svg>"
    )


def _svg_live_crest(pal: dict[str, str]) -> str:
    ink = pal["ink"]
    return (
        '<svg width="44" height="44" viewBox="0 0 48 48" fill="none" xmlns="http://www.w3.org/2000/svg">'
        f'<rect x="3" y="3" width="42" height="42" rx="8" fill="{pal["vermilion_soft"]}" stroke="{ink}" stroke-width="2.2"/>'
        f'<circle cx="24" cy="24" r="12" fill="{pal["panel"]}" stroke="{ink}" stroke-width="2"/>'
        f'<circle cx="24" cy="24" r="6" fill="{pal["vermilion"]}" stroke="{ink}" stroke-width="2"/>'
        f'<path d="M24 7V11M24 37V41M7 24H11M37 24H41" stroke="{ink}" stroke-width="2" stroke-linecap="round"/>'
        "</svg>"
    )


# ---------------------------------------------------------------------------
# Base Ligne Claire CSS
# ---------------------------------------------------------------------------

def _base_css(pal: dict[str, str], width: int = 780) -> str:
    return f"""
    * {{ box-sizing: border-box; margin: 0; padding: 0; }}
    html, body {{
      background: {pal["paper"]};
      color: {pal["text"]};
      font-family: "Noto Sans CJK SC", "DejaVu Sans", sans-serif;
      -webkit-font-smoothing: antialiased;
    }}
    body {{
      width: {width}px;
      padding: 0;
    }}
    .card-root {{
      width: {width}px;
      background-color: {pal["paper"]};
      background-image: radial-gradient({pal["paper_dot"]} 0.9px, transparent 0.9px);
      background-size: 16px 16px;
      padding: 18px 20px 20px 18px;
      display: flex;
      flex-direction: column;
      gap: 13px;
    }}
    .comic-panel {{
      background: {pal["panel"]};
      border: 2.2px solid {pal["ink"]};
      border-radius: 8px;
      box-shadow: 4px 4px 0 {pal["shadow"]};
      overflow: hidden;
    }}
    .masthead {{
      padding: 14px 16px;
      display: flex;
      flex-direction: column;
      gap: 11px;
      background: {pal["panel"]};
    }}
    .masthead-top {{
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 12px;
    }}
    .masthead-brand {{
      display: flex;
      align-items: center;
      gap: 12px;
      min-width: 0;
      flex: 1;
    }}
    .masthead-titles {{
      min-width: 0;
      flex: 1;
    }}
    .issue-tag {{
      display: inline-block;
      background: {pal["caption_bg"]};
      color: {pal["caption_fg"]};
      border: 1.5px solid {pal["ink"]};
      border-radius: 4px;
      padding: 1px 7px;
      font-size: 10px;
      font-weight: 800;
      letter-spacing: 0.06em;
      margin-bottom: 4px;
    }}
    .hero-title {{
      font-family: "Noto Serif CJK SC", "DejaVu Serif", serif;
      font-size: 21px;
      font-weight: 900;
      line-height: 1.22;
      color: {pal["text"]};
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }}
    .hero-sub {{
      font-size: 11.5px;
      color: {pal["muted"]};
      margin-top: 3px;
      font-weight: 500;
    }}
    .stamp {{
      display: inline-flex;
      align-items: center;
      gap: 5px;
      padding: 5px 11px;
      border: 1.8px solid {pal["ink"]};
      border-radius: 5px;
      box-shadow: 2px 2px 0 {pal["shadow"]};
      background: {pal["panel_alt"]};
      color: {pal["text"]};
      font-size: 11.5px;
      font-weight: 800;
      white-space: nowrap;
      flex-shrink: 0;
    }}
    .stamp-cobalt {{ background: {pal["cobalt"]}; color: {pal["on_solid"]}; }}
    .stamp-vermilion {{ background: {pal["vermilion"]}; color: {pal["on_solid"]}; }}
    .stamp-viridian {{ background: {pal["viridian"]}; color: {pal["on_solid"]}; }}
    .stamp-ochre {{ background: {pal["ochre"]}; color: #1C1A17; }}

    .ribbon-strip {{
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 10px;
      padding-top: 10px;
      border-top: 1.5px dashed {pal["rule"]};
    }}
    .ribbon-label {{
      font-size: 11px;
      font-weight: 800;
      color: {pal["muted"]};
      white-space: nowrap;
    }}
    .wl-tiles {{
      display: flex;
      align-items: center;
      gap: 5px;
      flex-wrap: nowrap;
    }}
    .wl-tile {{
      width: 24px;
      height: 22px;
      border: 1.6px solid {pal["ink"]};
      border-radius: 4px;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      font-size: 11px;
      font-weight: 900;
      box-shadow: 1.5px 1.5px 0 {pal["shadow"]};
    }}
    .wl-win {{ background: {pal["viridian"]}; color: {pal["on_solid"]}; }}
    .wl-loss {{ background: {pal["vermilion"]}; color: {pal["on_solid"]}; }}

    .kpi-grid {{
      display: grid;
      grid-template-columns: repeat(4, minmax(0, 1fr));
      gap: 11px;
    }}
    .kpi-box {{
      background: {pal["panel"]};
      border: 2px solid {pal["ink"]};
      border-radius: 7px;
      box-shadow: 3px 3px 0 {pal["shadow"]};
      padding: 10px 12px;
      display: flex;
      flex-direction: column;
      gap: 4px;
      min-width: 0;
    }}
    .kpi-box-head {{
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 6px;
    }}
    .kpi-label {{
      font-size: 11px;
      font-weight: 800;
      color: {pal["muted"]};
    }}
    .kpi-val {{
      font-family: "Noto Sans Mono CJK SC", "DejaVu Sans Mono", monospace;
      font-size: 20px;
      font-weight: 900;
      font-variant-numeric: tabular-nums;
      line-height: 1.18;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }}
    .kpi-val-zh {{
      font-family: "Noto Serif CJK SC", "DejaVu Serif", serif;
      font-size: 16px;
      font-weight: 900;
      line-height: 1.25;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }}
    .kpi-sub {{
      font-size: 10.5px;
      color: {pal["muted"]};
      font-weight: 600;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }}

    .panel-head {{
      padding: 8px 14px;
      background: {pal["panel_alt"]};
      border-bottom: 2px solid {pal["ink"]};
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 10px;
    }}
    .panel-head-title {{
      font-family: "Noto Serif CJK SC", "DejaVu Serif", serif;
      font-size: 13px;
      font-weight: 900;
      letter-spacing: 0.03em;
      display: inline-flex;
      align-items: center;
      gap: 7px;
    }}
    .panel-head-sub {{
      font-size: 10.5px;
      font-weight: 700;
      color: {pal["muted"]};
    }}
    .panel-head-cobalt {{
      background: {pal["cobalt"]};
      color: {pal["on_solid"]};
    }}
    .panel-head-cobalt .panel-head-sub {{ color: {pal["on_solid"]}; opacity: 0.9; }}
    .panel-head-vermilion {{
      background: {pal["vermilion"]};
      color: {pal["on_solid"]};
    }}
    .panel-head-vermilion .panel-head-sub {{ color: {pal["on_solid"]}; opacity: 0.9; }}

    .row {{
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 10px;
      padding: 8px 14px;
      border-bottom: 1.4px solid {pal["rule"]};
      font-size: 12px;
    }}
    .row:last-child {{ border-bottom: none; }}
    .row-hl {{ background: {pal["row_hl"]}; }}

    .pill {{
      display: inline-flex;
      align-items: center;
      justify-content: center;
      padding: 2px 7px;
      border: 1.5px solid {pal["ink"]};
      border-radius: 4px;
      font-size: 10.5px;
      font-weight: 900;
      line-height: 1.25;
      white-space: nowrap;
      flex-shrink: 0;
    }}
    .pill-win {{ background: {pal["viridian"]}; color: {pal["on_solid"]}; }}
    .pill-loss {{ background: {pal["vermilion"]}; color: {pal["on_solid"]}; }}
    .pill-ochre {{ background: {pal["ochre"]}; color: #1C1A17; }}
    .pill-cobalt {{ background: {pal["cobalt_soft"]}; color: {pal["text"]}; }}
    .pill-teal {{ background: {pal["teal_soft"]}; color: {pal["text"]}; }}
    .pill-mini {{ padding: 1px 5px; font-size: 9.5px; }}

    .role-svg {{ flex-shrink: 0; display: block; }}
    .mono {{
      font-family: "Noto Sans Mono CJK SC", "DejaVu Sans Mono", monospace;
      font-variant-numeric: tabular-nums;
    }}
    .muted {{ color: {pal["muted"]}; }}
    .win-txt {{ color: {pal["viridian"]}; }}
    .loss-txt {{ color: {pal["vermilion"]}; }}
    .cobalt-txt {{ color: {pal["cobalt"]}; }}
    .ochre-txt {{ color: {pal["ochre"]}; }}

    .ink-bar-track {{
      width: 100%;
      height: 8px;
      background: {pal["bar_track"]};
      border: 1.4px solid {pal["ink"]};
      border-radius: 3px;
      overflow: hidden;
    }}
    .ink-bar-fill {{
      height: 100%;
      border-right: 1px solid {pal["ink"]};
    }}
    .ink-bar-fill-zero {{
      height: 100%;
      border-right: none;
    }}

    .chips-strip {{
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: 10px;
    }}
    .champ-chip {{
      background: {pal["panel"]};
      border: 1.8px solid {pal["ink"]};
      border-radius: 6px;
      box-shadow: 2.5px 2.5px 0 {pal["shadow"]};
      padding: 8px 10px;
      display: flex;
      align-items: center;
      gap: 9px;
      min-width: 0;
    }}
    .champ-chip-body {{
      min-width: 0;
      flex: 1;
    }}
    .champ-chip-name {{
      font-size: 12.5px;
      font-weight: 900;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }}
    .champ-chip-meta {{
      font-size: 10.5px;
      color: {pal["muted"]};
      margin-top: 2px;
      font-weight: 600;
    }}

    .caption-note {{
      background: {pal["caption_bg"]};
      color: {pal["caption_fg"]};
      border: 1.8px solid {pal["ink"]};
      border-radius: 6px;
      box-shadow: 2.5px 2.5px 0 {pal["shadow"]};
      padding: 8px 13px;
      font-size: 11.5px;
      font-weight: 700;
      line-height: 1.45;
    }}

    .rank-num {{
      display: inline-flex;
      align-items: center;
      justify-content: center;
      width: 26px;
      height: 22px;
      border: 1.5px solid {pal["ink"]};
      border-radius: 4px;
      background: {pal["panel_alt"]};
      font-family: "Noto Sans Mono CJK SC", "DejaVu Sans Mono", monospace;
      font-size: 11px;
      font-weight: 900;
      flex-shrink: 0;
    }}
    .rank-1 {{ background: {pal["ochre"]}; color: #1C1A17; }}

    .versus-bar {{
      display: grid;
      grid-template-columns: 1fr auto 1fr;
      align-items: center;
      gap: 10px;
      padding: 9px 12px;
      background: {pal["panel_alt"]};
      border: 1.8px solid {pal["ink"]};
      border-radius: 6px;
    }}
    .vs-side {{
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      padding: 6px 10px;
      border: 1.6px solid {pal["ink"]};
      border-radius: 5px;
    }}
    .vs-blue {{ background: {pal["cobalt_soft"]}; }}
    .vs-red {{ background: {pal["vermilion_soft"]}; }}
    .vs-score {{
      font-family: "Noto Sans Mono CJK SC", "DejaVu Sans Mono", monospace;
      font-size: 20px;
      font-weight: 900;
      line-height: 1;
    }}
    .vs-mid {{
      font-family: "Noto Serif CJK SC", "DejaVu Serif", serif;
      font-size: 13px;
      font-weight: 900;
      padding: 3px 8px;
      border: 1.6px solid {pal["ink"]};
      border-radius: 4px;
      background: {pal["caption_bg"]};
      color: {pal["caption_fg"]};
    }}
    .obj-meta {{
      font-size: 10px;
      color: {pal["muted"]};
      font-weight: 700;
      margin-top: 2px;
    }}

    .compare-grid {{
      display: grid;
      grid-template-columns: 306px minmax(0, 1fr);
      gap: 12px;
      align-items: stretch;
    }}
    .radar-wrap {{
      padding: 12px;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 8px;
    }}
    .legend-row {{
      display: flex;
      flex-wrap: wrap;
      gap: 6px;
      justify-content: center;
    }}
    .legend-chip {{
      display: inline-flex;
      align-items: center;
      gap: 5px;
      padding: 2px 8px;
      border: 1.4px solid {pal["ink"]};
      border-radius: 4px;
      background: {pal["panel_alt"]};
      font-size: 10.5px;
      font-weight: 800;
    }}
    .legend-dot {{
      width: 9px;
      height: 9px;
      border: 1.3px solid {pal["ink"]};
      border-radius: 2px;
      flex-shrink: 0;
    }}
    .cmp-table {{
      width: 100%;
      border-collapse: collapse;
      font-size: 11.5px;
    }}
    .cmp-table th {{
      background: {pal["panel_alt"]};
      border-bottom: 1.8px solid {pal["ink"]};
      padding: 7px 8px;
      text-align: right;
      font-size: 10.5px;
      font-weight: 800;
      color: {pal["muted"]};
      white-space: nowrap;
    }}
    .cmp-table th:first-child {{ text-align: left; padding-left: 12px; }}
    .cmp-table td {{
      padding: 8px 8px;
      border-bottom: 1.2px solid {pal["rule"]};
      text-align: right;
      font-variant-numeric: tabular-nums;
      white-space: nowrap;
    }}
    .cmp-table td:first-child {{
      text-align: left;
      padding-left: 12px;
      max-width: 130px;
      overflow: hidden;
      text-overflow: ellipsis;
    }}
    .cmp-table tr:last-child td {{ border-bottom: none; }}
    .best-cell {{
      font-weight: 900;
      color: {pal["viridian"]};
    }}

    .empty-state {{
      padding: 22px 18px;
      text-align: center;
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 8px;
    }}
    .empty-title {{
      font-family: "Noto Serif CJK SC", "DejaVu Serif", serif;
      font-size: 14px;
      font-weight: 900;
    }}
    .empty-desc {{
      font-size: 11.5px;
      color: {pal["muted"]};
      line-height: 1.5;
    }}

    .footer {{
      display: flex;
      justify-content: space-between;
      align-items: center;
      font-size: 10.5px;
      font-weight: 700;
      color: {pal["muted"]};
      padding: 2px 4px 0 4px;
    }}
    """


def _wrap_doc(body_inner: str, pal: dict[str, str], width: int = 780) -> str:
    return (
        '<!doctype html><html lang="zh-CN"><head><meta charset="utf-8">'
        f"<style>{_base_css(pal, width=width)}</style></head><body>"
        f'<main id="ori-card-root" class="card-root">{body_inner}</main>'
        "</body></html>"
    )


# ---------------------------------------------------------------------------
# 1. Recent Matches Card (近期战绩档案)
# ---------------------------------------------------------------------------

def render_recent_matches_html(payload: dict[str, Any], theme: str = _DEFAULT_THEME) -> str:
    pal = _palette(theme)
    player = payload.get("player") or {}
    summary = payload.get("summary") or {}
    matches = payload.get("matches") or []

    name = str(player.get("gameName") or "召唤师")
    tag = str(player.get("tagLine") or "")
    title_name = f"{name} #{tag}" if tag else name
    group_nick = str(player.get("groupNickname") or "").strip()
    nick_note = f" · 群昵称：{group_nick}" if group_nick and group_nick != name else ""

    sample_size = int(summary.get("sampleSize", len(matches)))
    total_db = int(summary.get("totalInDb", len(matches)))
    wins = int(summary.get("wins", 0))
    losses = int(summary.get("losses", 0))
    win_rate_pct = round(float(summary.get("winRate", 0)) * 100, 1)
    avg_kda = float(summary.get("avgKda", 0))
    avg_dmg = float(summary.get("avgDamage", 0))

    # Derive avg K/D/A, avg DPM, top champions from match rows
    shown = matches[:10]
    if shown:
        avg_k = sum(float(m.get("kills", 0)) for m in shown) / len(shown)
        avg_d = sum(float(m.get("deaths", 0)) for m in shown) / len(shown)
        avg_a = sum(float(m.get("assists", 0)) for m in shown) / len(shown)
        dpm_vals = [
            float(m.get("damage_per_minute") or m.get("calc_damage_to_champs_per_minute") or 0)
            for m in shown
        ]
        avg_dpm = sum(dpm_vals) / len(dpm_vals) if dpm_vals else 0.0
        max_dmg = max(1.0, max(float(m.get("total_damage_dealt_to_champions", 0)) for m in shown))
    else:
        avg_k = avg_d = avg_a = avg_dpm = 0.0
        max_dmg = 1.0

    # Win/Loss filmstrip tiles
    wl_tiles = "".join(
        f'<span class="wl-tile {"wl-win" if m.get("win") else "wl-loss"}">{"胜" if m.get("win") else "负"}</span>'
        for m in shown
    )

    # Top 3 champions in the sample
    champ_agg: dict[tuple[str, str], dict[str, Any]] = {}
    for m in matches:
        cz, _, crole = champion_info(m.get("champion_id"), m.get("champion_name"))
        key = (cz, crole)
        bucket = champ_agg.setdefault(key, {"games": 0, "wins": 0, "k": 0.0, "d": 0.0, "a": 0.0})
        bucket["games"] += 1
        bucket["wins"] += 1 if m.get("win") else 0
        bucket["k"] += float(m.get("kills", 0))
        bucket["d"] += float(m.get("deaths", 0))
        bucket["a"] += float(m.get("assists", 0))
    top_champs = sorted(
        champ_agg.items(),
        key=lambda kv: (kv[1]["games"], kv[1]["wins"]),
        reverse=True,
    )[:3]

    top_champs_html = ""
    if top_champs:
        cards = []
        for (cz, crole), st in top_champs:
            g = st["games"]
            w = st["wins"]
            wr = round((w / g) * 100) if g else 0
            kda_v = (st["k"] + st["a"]) / max(1.0, st["d"])
            wr_cls = "win-txt" if wr >= 50 else "loss-txt"
            cards.append(
                '<div class="champ-chip">'
                f'{_svg_role_badge(crole, pal, size=30)}'
                '<div class="champ-chip-body">'
                f'<div class="champ-chip-name">{_esc(cz)}</div>'
                f'<div class="champ-chip-meta mono">{g}场 · <span class="{wr_cls}" style="font-weight:900;">{wr}%</span> · KDA {kda_v:.1f}</div>'
                "</div></div>"
            )
        top_champs_html = f'<section class="chips-strip" style="grid-template-columns:repeat({len(top_champs)}, minmax(0, 1fr));">{"".join(cards)}</section>'

    # Match rows
    rows_html = []
    for m in shown:
        win = bool(m.get("win"))
        cz, ctitle, crole = champion_info(m.get("champion_id"), m.get("champion_name"))
        qname = queue_zh(m.get("queue_id"), m.get("game_mode"))
        pos = position_zh(m.get("individual_position") or m.get("position"))
        mk = multikill_zh(m)

        k = int(round(float(m.get("kills", 0))))
        d = int(round(float(m.get("deaths", 0))))
        a = int(round(float(m.get("assists", 0))))
        kda = float(m.get("calc_kda") or m.get("kda") or ((k + a) / max(1, d)))
        dmg = float(m.get("total_damage_dealt_to_champions", 0))
        kp = float(m.get("kill_participation") or m.get("kill_participation_rate") or 0)
        dur = fmt_duration_zh(m.get("game_duration", 0))
        tstr = _fmt_time(m.get("game_creation", 0))
        dmg_pct = min(100, int(round((dmg / max_dmg) * 100)))
        bar_color = pal["viridian"] if win else pal["vermilion"]

        meta_bits = [qname]
        if pos:
            meta_bits.append(pos)
        meta_bits.append(dur)
        if tstr:
            meta_bits.append(tstr)

        title_tag = f'<span class="muted" style="font-size:10px;font-weight:600;margin-left:4px;">{ _esc(ctitle) }</span>' if ctitle and ctitle != cz else ""
        mk_tag = f'<span class="pill pill-ochre pill-mini" style="margin-left:5px;">{_esc(mk)}</span>' if mk else ""
        kp_txt = f" · 参团 {int(round(kp * 100))}%" if kp > 0 else ""

        rows_html.append(
            '<div class="row">'
            '<div style="display:flex;align-items:center;gap:9px;min-width:0;flex:1.55;">'
            f'<span class="pill {"pill-win" if win else "pill-loss"}">{"胜" if win else "负"}</span>'
            f'{_svg_role_badge(crole, pal, size=28)}'
            '<div style="min-width:0;flex:1;">'
            f'<div style="display:flex;align-items:center;min-width:0;"><span style="font-weight:900;font-size:12.5px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">{_esc(cz)}</span>{title_tag}{mk_tag}</div>'
            f'<div class="muted" style="font-size:10px;margin-top:1px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">{_esc(" · ".join(meta_bits))}</div>'
            "</div></div>"
            '<div style="width:145px;text-align:center;flex-shrink:0;">'
            f'<div class="mono" style="font-weight:800;font-size:12.5px;">{k} / <span class="loss-txt">{d}</span> / {a}</div>'
            f'<div class="mono muted" style="font-size:10px;margin-top:1px;">KDA {kda:.2f}{kp_txt}</div>'
            "</div>"
            '<div style="width:132px;flex-shrink:0;">'
            f'<div style="display:flex;justify-content:space-between;font-size:10.5px;margin-bottom:3px;"><span class="muted">伤害</span><strong class="mono">{fmt_num_zh(dmg)}</strong></div>'
            f'<div class="ink-bar-track"><div class="{"ink-bar-fill" if 0 < dmg_pct < 99 else "ink-bar-fill-zero"}" style="width:{dmg_pct}%;background:{bar_color};"></div></div>'
            "</div>"
            "</div>"
        )

    wr_cls = "win-txt" if win_rate_pct >= 50 else "loss-txt"
    wr_bar_color = pal["viridian"] if win_rate_pct >= 50 else pal["vermilion"]

    body = (
        '<section class="comic-panel masthead">'
        '<div class="masthead-top">'
        '<div class="masthead-brand">'
        f"{_svg_orianna_crest(pal, 46)}"
        '<div class="masthead-titles">'
        '<span class="issue-tag">英雄联盟 · 近期战绩卷宗</span>'
        f'<div class="hero-title">{_esc(title_name)}</div>'
        f'<div class="hero-sub">本群授权档案 · 累计入库 {total_db} 场{ _esc(nick_note) }</div>'
        "</div></div>"
        f'<span class="stamp stamp-ochre">采样 {sample_size} 场</span>'
        "</div>"
        + (
            '<div class="ribbon-strip">'
            '<span class="ribbon-label">近期胜负走势（新 → 旧）</span>'
            f'<div class="wl-tiles">{wl_tiles}</div>'
            "</div>"
            if wl_tiles
            else ""
        )
        + "</section>"
        '<section class="kpi-grid">'
        '<div class="kpi-box">'
        '<div class="kpi-label">近期胜率</div>'
        f'<div class="kpi-val {wr_cls}">{win_rate_pct:.1f}%</div>'
        f'<div class="ink-bar-track" style="margin-top:2px;"><div class="ink-bar-fill" style="width:{min(100, max(0, int(round(win_rate_pct))))}%;background:{wr_bar_color};"></div></div>'
        "</div>"
        '<div class="kpi-box">'
        '<div class="kpi-label">胜负战绩</div>'
        f'<div class="kpi-val"><span class="win-txt">{wins}胜</span> <span class="loss-txt">{losses}负</span></div>'
        f'<div class="kpi-sub">近 {sample_size} 场统计</div>'
        "</div>"
        '<div class="kpi-box">'
        '<div class="kpi-label">场均 KDA</div>'
        f'<div class="kpi-val">{avg_kda:.2f}</div>'
        f'<div class="kpi-sub mono">场均 {avg_k:.1f} / {avg_d:.1f} / {avg_a:.1f}</div>'
        "</div>"
        '<div class="kpi-box">'
        '<div class="kpi-label">场均英雄伤害</div>'
        f'<div class="kpi-val">{fmt_num_zh(avg_dmg)}</div>'
        f'<div class="kpi-sub mono">分均伤害 {fmt_num_zh(avg_dpm)}</div>'
        "</div>"
        "</section>"
        f"{top_champs_html}"
        '<section class="comic-panel">'
        '<div class="panel-head">'
        '<span class="panel-head-title">最近对局明细</span>'
        '<span class="panel-head-sub">英雄 · 战绩 · 英雄伤害</span>'
        "</div>"
        f'{"".join(rows_html) if rows_html else "<div class=empty-state><div class=empty-title>暂无对局记录</div><div class=empty-desc>完成对局并同步后将自动展示在此处。</div></div>"}'
        "</section>"
        '<footer class="footer">'
        "<span>发条战绩档案 · 群内授权视图</span>"
        "<span>附带链接可查看完整十人交互战报</span>"
        "</footer>"
    )
    return _wrap_doc(body, pal, width=780)


# ---------------------------------------------------------------------------
# 2. 10-Player Match Review Card (十人对局复盘卷宗)
# ---------------------------------------------------------------------------

def _render_gold_timeline_svg(frames: list[dict[str, Any]], pal: dict[str, str]) -> str:
    if len(frames) < 2:
        return ""
    pts = [(int(f.get("minute", idx)), int(f.get("gold_diff_blue", 0))) for idx, f in enumerate(frames)]
    max_abs = max(1000, max(abs(g) for _, g in pts))
    max_min = max(1, max(m for m, _ in pts))

    w, h = 768, 126
    pad_l, pad_r, pad_t, pad_b = 54, 18, 16, 24
    cw = w - pad_l - pad_r
    ch = h - pad_t - pad_b
    mid_y = pad_t + ch / 2.0

    def xy(minute: int, diff: int) -> tuple[float, float]:
        x = pad_l + (minute / max_min) * cw
        y = mid_y - (diff / max_abs) * (ch / 2.0 - 4)
        return x, y

    coords = [xy(m, g) for m, g in pts]
    poly_line = " ".join(f"{x:.1f},{y:.1f}" for x, y in coords)
    area_pts = f"{coords[0][0]:.1f},{mid_y:.1f} " + poly_line + f" {coords[-1][0]:.1f},{mid_y:.1f}"

    peak_blue = max(pts, key=lambda p: p[1])
    peak_red = min(pts, key=lambda p: p[1])
    note = f"蓝方最大领先 {fmt_num_zh(max(0, peak_blue[1]))}（{peak_blue[0]}分） · 红方最大领先 {fmt_num_zh(max(0, -peak_red[1]))}（{peak_red[0]}分）"

    ink = pal["ink"]
    ticks = ""
    for frac in (0.0, 0.25, 0.5, 0.75, 1.0):
        tx = pad_l + frac * cw
        tm = int(round(frac * max_min))
        ticks += f'<text x="{tx:.1f}" y="{h - 6}" text-anchor="middle" font-size="9.5" fill="{pal["muted"]}" font-weight="700">{tm}分</text>'

    svg = (
        f'<svg width="100%" viewBox="0 0 {w} {h}" xmlns="http://www.w3.org/2000/svg">'
        "<defs>"
        f'<clipPath id="clip-blue"><rect x="{pad_l}" y="{pad_t}" width="{cw}" height="{mid_y - pad_t:.1f}"/></clipPath>'
        f'<clipPath id="clip-red"><rect x="{pad_l}" y="{mid_y:.1f}" width="{cw}" height="{pad_t + ch - mid_y:.1f}"/></clipPath>'
        "</defs>"
        f'<rect x="{pad_l}" y="{pad_t}" width="{cw}" height="{ch}" fill="{pal["panel_alt"]}" stroke="{ink}" stroke-width="1.5"/>'
        f'<line x1="{pad_l}" y1="{mid_y:.1f}" x2="{pad_l + cw}" y2="{mid_y:.1f}" stroke="{ink}" stroke-width="1.3" stroke-dasharray="4 3"/>'
        f'<polygon points="{area_pts}" fill="{pal["cobalt"]}" fill-opacity="0.34" clip-path="url(#clip-blue)"/>'
        f'<polygon points="{area_pts}" fill="{pal["vermilion"]}" fill-opacity="0.34" clip-path="url(#clip-red)"/>'
        f'<polyline points="{poly_line}" fill="none" stroke="{ink}" stroke-width="2.2" stroke-linejoin="round" stroke-linecap="round"/>'
        f'<text x="{pad_l - 6}" y="{pad_t + 10}" text-anchor="end" font-size="9.5" fill="{pal["cobalt"]}" font-weight="800">+{fmt_num_zh(max_abs)}</text>'
        f'<text x="{pad_l - 6}" y="{mid_y + 3:.1f}" text-anchor="end" font-size="9.5" fill="{pal["muted"]}" font-weight="800">持平</text>'
        f'<text x="{pad_l - 6}" y="{pad_t + ch - 2}" text-anchor="end" font-size="9.5" fill="{pal["vermilion"]}" font-weight="800">-{fmt_num_zh(max_abs)}</text>'
        f"{ticks}"
        "</svg>"
    )
    return (
        '<section class="comic-panel">'
        '<div class="panel-head">'
        '<span class="panel-head-title">经济差时间线</span>'
        f'<span class="panel-head-sub">{_esc(note)}</span>'
        "</div>"
        f'<div style="padding:10px 14px 6px 14px;">{svg}</div>'
        "</section>"
    )


def _perf_score(p: dict[str, Any], max_dmg: float) -> float:
    k = float(p.get("kills", 0))
    d = float(p.get("deaths", 0))
    a = float(p.get("assists", 0))
    kda = (k + a * 0.85) / max(1.0, d)
    dmg_ratio = float(p.get("total_damage_dealt_to_champions", 0)) / max(1.0, max_dmg)
    kp = float(p.get("kill_participation") or p.get("kill_participation_rate") or 0)
    return kda * 2.2 + dmg_ratio * 5.0 + kp * 2.5


def render_match_review_html(payload: dict[str, Any], theme: str = _DEFAULT_THEME) -> str:
    pal = _palette(theme)
    detail = payload.get("detail") or {}
    info = detail.get("match_info") or {}
    participants = detail.get("participants") or []
    group_members = payload.get("groupMembers") or []
    member_puuids = {m.get("puuid") for m in group_members if m.get("puuid")}

    max_dmg = max(
        [1.0] + [float(p.get("total_damage_dealt_to_champions", 0)) for p in participants]
    )
    any_vision = any(float(p.get("vision_score", 0)) > 0 for p in participants)

    # Identify top damage player overall and MVP/SVP per side
    top_dmg_idx = -1
    if participants:
        top_dmg_idx = max(
            range(len(participants)),
            key=lambda i: float(participants[i].get("total_damage_dealt_to_champions", 0)),
        )

    teams_raw = {int(t.get("team_id", 0)): t for t in (info.get("teams") or []) if isinstance(t, dict)}

    def team_summary_obj(tid: int) -> str:
        t = teams_raw.get(tid) or {}
        bits = []
        towers = int((t.get("tower") or {}).get("kills", 0))
        dragons = int((t.get("dragon") or {}).get("kills", 0))
        barons = int((t.get("baron") or {}).get("kills", 0))
        inhibs = int((t.get("inhibitor") or {}).get("kills", 0))
        if towers:
            bits.append(f"推塔 {towers}")
        if inhibs:
            bits.append(f"水晶 {inhibs}")
        if dragons:
            bits.append(f"小龙 {dragons}")
        if barons:
            bits.append(f"大龙 {barons}")
        return " · ".join(bits)

    blue_players = [(i, p) for i, p in enumerate(participants) if int(p.get("team_id", 0)) == 100]
    red_players = [(i, p) for i, p in enumerate(participants) if int(p.get("team_id", 0)) == 200]
    blue_kills = sum(int(round(float(p.get("kills", 0)))) for _, p in blue_players)
    red_kills = sum(int(round(float(p.get("kills", 0)))) for _, p in red_players)
    blue_win = any(bool(p.get("win")) for _, p in blue_players)
    red_win = any(bool(p.get("win")) for _, p in red_players)

    team_sections = []
    for tid, label, head_cls, bar_color, side_players, side_kills, side_win in (
        (100, "蓝色方", "panel-head-cobalt", pal["cobalt"], blue_players, blue_kills, blue_win),
        (200, "红色方", "panel-head-vermilion", pal["vermilion"], red_players, red_kills, red_win),
    ):
        side_gold = sum(float(p.get("gold_earned", 0)) for _, p in side_players)
        side_dmg_total = max(1.0, sum(float(p.get("total_damage_dealt_to_champions", 0)) for _, p in side_players))
        best_side_idx = (
            max(side_players, key=lambda ip: _perf_score(ip[1], max_dmg))[0]
            if side_players
            else -1
        )
        rows = []
        for idx, p in side_players:
            is_member = p.get("puuid") in member_puuids
            cid = p.get("champion_id")
            cname_raw = p.get("champion_name")
            cz, _, crole = champion_info(cid, cname_raw)
            raw_pname = p.get("riot_id_game_name") or p.get("summoner_name") or ""
            pname = localize_player_name(raw_pname, cid, cname_raw)
            lvl = int(round(float(p.get("champ_level", 0))))
            pos = position_zh(p.get("individual_position") or p.get("position"))

            k = int(round(float(p.get("kills", 0))))
            d = int(round(float(p.get("deaths", 0))))
            a = int(round(float(p.get("assists", 0))))
            kda = float(p.get("calc_kda") or p.get("kda") or ((k + a) / max(1, d)))
            kp = float(p.get("kill_participation") or p.get("kill_participation_rate") or 0)
            dmg = float(p.get("total_damage_dealt_to_champions", 0))
            dmg_share = int(round((dmg / side_dmg_total) * 100))
            dmg_pct = min(100, int(round((dmg / max_dmg) * 100)))
            gold = fmt_num_zh(p.get("gold_earned", 0))
            cs = int(round(float(p.get("total_minions_killed", 0)) + float(p.get("neutral_minions_killed", 0))))
            vision = int(round(float(p.get("vision_score", 0))))
            taken = fmt_num_zh(p.get("total_damage_taken", 0))
            mk = multikill_zh(p)

            tags = []
            if is_member:
                tags.append('<span class="pill pill-ochre pill-mini">本群</span>')
            if idx == best_side_idx:
                tags.append(
                    '<span class="pill pill-win pill-mini">MVP</span>'
                    if side_win
                    else '<span class="pill pill-cobalt pill-mini">SVP</span>'
                )
            if idx == top_dmg_idx and len(participants) >= 2:
                tags.append('<span class="pill pill-teal pill-mini">最高输出</span>')
            if mk in {"三杀", "四杀", "五杀"}:
                tags.append(f'<span class="pill pill-ochre pill-mini">{mk}</span>')

            sub_bits = [cz]
            if lvl > 0:
                sub_bits.append(f"{lvl}级")
            if pos:
                sub_bits.append(pos)
            kp_str = f"参团 {int(round(kp * 100))}%" if kp > 0 else f"KDA {kda:.1f}"
            sec_stat = f"补刀 {cs} · 视野 {vision}" if any_vision else f"补刀 {cs} · 承伤 {taken}"

            rows.append(
                f'<div class="row{" row-hl" if is_member else ""}">'
                '<div style="display:flex;align-items:center;gap:9px;min-width:0;flex:1.65;">'
                f'{_svg_role_badge(crole, pal, size=28)}'
                '<div style="min-width:0;flex:1;">'
                f'<div style="display:flex;align-items:center;gap:5px;min-width:0;">'
                f'<span style="font-weight:900;font-size:12px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">{_esc(pname)}</span>'
                f'{"".join(tags)}'
                "</div>"
                f'<div class="muted" style="font-size:10px;margin-top:1px;">{_esc(" · ".join(sub_bits))}</div>'
                "</div></div>"
                '<div style="width:128px;text-align:center;flex-shrink:0;">'
                f'<div class="mono" style="font-weight:800;font-size:12px;">{k} / <span class="loss-txt">{d}</span> / {a}</div>'
                f'<div class="mono muted" style="font-size:10px;margin-top:1px;">KDA {kda:.2f} · {kp_str}</div>'
                "</div>"
                '<div style="width:146px;flex-shrink:0;">'
                f'<div style="display:flex;justify-content:space-between;font-size:10.5px;margin-bottom:3px;"><strong class="mono">{fmt_num_zh(dmg)}</strong><span class="mono muted">占 {dmg_share}%</span></div>'
                f'<div class="ink-bar-track"><div class="{"ink-bar-fill" if 0 < dmg_pct < 99 else "ink-bar-fill-zero"}" style="width:{dmg_pct}%;background:{bar_color};"></div></div>'
                "</div>"
                '<div style="width:132px;text-align:right;flex-shrink:0;">'
                f'<div class="mono" style="font-weight:800;font-size:11.5px;">{gold}金</div>'
                f'<div class="mono muted" style="font-size:10px;margin-top:1px;">{sec_stat}</div>'
                "</div>"
                "</div>"
            )

        team_sections.append(
            '<section class="comic-panel">'
            f'<div class="panel-head {head_cls}">'
            f'<span class="panel-head-title">{label} · {"胜利" if side_win else "落败"}</span>'
            f'<span class="panel-head-sub mono">总击杀 {side_kills} · 团队经济 {fmt_num_zh(side_gold)}</span>'
            "</div>"
            f'{"".join(rows)}'
            "</section>"
        )

    qlabel = queue_zh(info.get("queue_id"), info.get("game_mode"))
    dur_str = fmt_duration_zh(info.get("game_duration", 0))
    t_str = _fmt_time(info.get("game_creation", 0))
    gid_str = info.get("game_id") or "-"
    tl_frames = (detail.get("timeline") or {}).get("frames") or []
    tl_html = _render_gold_timeline_svg(tl_frames, pal)
    blue_obj = team_summary_obj(100)
    red_obj = team_summary_obj(200)

    body = (
        '<section class="comic-panel masthead">'
        '<div class="masthead-top">'
        '<div class="masthead-brand">'
        f"{_svg_orianna_crest(pal, 46)}"
        '<div class="masthead-titles">'
        '<span class="issue-tag">英雄联盟 · 十人对局复盘卷宗</span>'
        f'<div class="hero-title">{_esc(qlabel)} · 十人复盘</div>'
        f'<div class="hero-sub">对局编号 #{_esc(gid_str)} · 时长 {dur_str}{(" · " + t_str) if t_str else ""}</div>'
        "</div></div>"
        f'<span class="stamp stamp-ochre">本群 {len(group_members)} 人出战</span>'
        "</div>"
        '<div class="versus-bar">'
        '<div class="vs-side vs-blue">'
        '<div>'
        f'<div style="font-weight:900;font-size:12.5px;">蓝色方 · <span class="{"win-txt" if blue_win else "loss-txt"}">{"胜" if blue_win else "负"}</span></div>'
        f'{f"<div class=obj-meta>{_esc(blue_obj)}</div>" if blue_obj else ""}'
        "</div>"
        f'<div class="vs-score cobalt-txt">{blue_kills}</div>'
        "</div>"
        '<div class="vs-mid">对决</div>'
        '<div class="vs-side vs-red">'
        f'<div class="vs-score loss-txt">{red_kills}</div>'
        '<div style="text-align:right;">'
        f'<div style="font-weight:900;font-size:12.5px;"><span class="{"win-txt" if red_win else "loss-txt"}">{"胜" if red_win else "负"}</span> · 红色方</div>'
        f'{f"<div class=obj-meta>{_esc(red_obj)}</div>" if red_obj else ""}'
        "</div>"
        "</div>"
        "</div>"
        "</section>"
        f"{tl_html}"
        f'{"".join(team_sections)}'
        '<footer class="footer">'
        "<span>非本群授权玩家已自动匿名脱敏</span>"
        "<span>发条十人复盘引擎 · 点击链接查看交互详情</span>"
        "</footer>"
    )
    return _wrap_doc(body, pal, width=840)


# ---------------------------------------------------------------------------
# 3. Squad Synergy Card (车队开黑羁绊榜)
# ---------------------------------------------------------------------------

def render_synergy_html(payload: dict[str, Any], theme: str = _DEFAULT_THEME) -> str:
    pal = _palette(theme)
    player = payload.get("player") or {}
    teammates = payload.get("teammates") or []
    name = str(player.get("gameName") or "召唤师")
    tag = str(player.get("tagLine") or "")
    title_name = f"{name} #{tag}" if tag else name

    spotlight_html = ""
    if len(teammates) >= 2:
        most_games = max(teammates, key=lambda t: int(t.get("gamesTogether", 0)))
        best_wr_pool = [t for t in teammates if int(t.get("gamesTogether", 0)) >= 2] or teammates
        best_wr = max(best_wr_pool, key=lambda t: (float(t.get("winRate", 0)), int(t.get("gamesTogether", 0))))
        best_kda = max(
            teammates,
            key=lambda t: float(t.get("avgKdaSelf", 0)) + float(t.get("avgKdaTeammate", 0)),
        )
        spotlight_html = (
            '<section class="chips-strip">'
            '<div class="kpi-box">'
            '<div class="kpi-label">最铁开黑搭档</div>'
            f'<div class="kpi-val-zh">{_esc(most_games.get("gameName") or "群友")}</div>'
            f'<div class="kpi-sub mono">同队 {int(most_games.get("gamesTogether", 0))} 场</div>'
            "</div>"
            '<div class="kpi-box">'
            '<div class="kpi-label">上分福星</div>'
            f'<div class="kpi-val-zh win-txt">{_esc(best_wr.get("gameName") or "群友")}</div>'
            f'<div class="kpi-sub mono">同队胜率 {round(float(best_wr.get("winRate", 0)) * 100, 1):.1f}%</div>'
            "</div>"
            '<div class="kpi-box">'
            '<div class="kpi-label">双人火力核心</div>'
            f'<div class="kpi-val-zh cobalt-txt">{_esc(best_kda.get("gameName") or "群友")}</div>'
            f'<div class="kpi-sub mono">双人 KDA {float(best_kda.get("avgKdaSelf", 0)):.2f} / {float(best_kda.get("avgKdaTeammate", 0)):.2f}</div>'
            "</div>"
            "</section>"
        )
    elif len(teammates) == 1:
        t0 = teammates[0]
        g0 = int(t0.get("gamesTogether", 0))
        w0 = int(t0.get("winsTogether", 0))
        wr0 = round(float(t0.get("winRate", 0)) * 100, 1)
        spotlight_html = (
            '<section class="chips-strip">'
            '<div class="kpi-box">'
            '<div class="kpi-label">当前开黑搭档</div>'
            f'<div class="kpi-val-zh">{_esc(t0.get("gameName") or "群友")}</div>'
            f'<div class="kpi-sub mono">同队 {g0} 场（{w0}胜{max(0, g0 - w0)}负）</div>'
            "</div>"
            '<div class="kpi-box">'
            '<div class="kpi-label">同队胜率</div>'
            f'<div class="kpi-val {"win-txt" if wr0 >= 50 else "loss-txt"}">{wr0:.1f}%</div>'
            '<div class="kpi-sub">本群唯一同队记录</div>'
            "</div>"
            '<div class="kpi-box">'
            '<div class="kpi-label">双人场均 KDA</div>'
            f'<div class="kpi-val cobalt-txt">{float(t0.get("avgKdaSelf", 0)):.2f} / {float(t0.get("avgKdaTeammate", 0)):.2f}</div>'
            '<div class="kpi-sub">本人 / 搭档</div>'
            "</div>"
            "</section>"
        )

    rows = []
    for idx, t in enumerate(teammates[:10], start=1):
        wr = round(float(t.get("winRate", 0)) * 100, 1)
        games = int(t.get("gamesTogether", 0))
        wins = int(t.get("winsTogether", 0))
        losses = max(0, games - wins)
        kda_self = float(t.get("avgKdaSelf", 0))
        kda_tm = float(t.get("avgKdaTeammate", 0))
        wr_cls = "win-txt" if wr >= 55 else ("loss-txt" if wr < 45 else "cobalt-txt")
        bar_col = pal["viridian"] if wr >= 55 else (pal["vermilion"] if wr < 45 else pal["cobalt"])
        tname = str(t.get("gameName") or "群友")
        rows.append(
            '<div class="row">'
            '<div style="display:flex;align-items:center;gap:9px;min-width:0;flex:1.4;">'
            f'<span class="rank-num{" rank-1" if idx == 1 else ""}">{idx:02d}</span>'
            f'<span style="font-weight:900;font-size:12.5px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">{_esc(tname)}</span>'
            "</div>"
            f'<div class="mono" style="width:136px;text-align:center;flex-shrink:0;">同队 <strong>{games}</strong> 场 <span class="muted">({wins}胜{losses}负)</span></div>'
            '<div style="width:136px;flex-shrink:0;">'
            f'<div style="display:flex;justify-content:space-between;font-size:10.5px;margin-bottom:3px;"><span class="muted">胜率</span><strong class="mono {wr_cls}">{wr:.1f}%</strong></div>'
            f'<div class="ink-bar-track"><div class="ink-bar-fill" style="width:{min(100, max(0, int(round(wr))))}%;background:{bar_col};"></div></div>'
            "</div>"
            f'<div class="mono muted" style="width:154px;text-align:right;flex-shrink:0;">我 {kda_self:.2f} · 友 {kda_tm:.2f}</div>'
            "</div>"
        )

    empty_block = (
        '<div class="empty-state">'
        '<div class="empty-title">暂未检测到本群授权成员同队记录</div>'
        '<div class="empty-desc">邀请一起开黑的群友在群内发送 <strong>/lol 绑定 游戏名#标签</strong> 完成认领，即可自动统计开黑胜率与羁绊排行。</div>'
        "</div>"
    )

    body = (
        '<section class="comic-panel masthead">'
        '<div class="masthead-top">'
        '<div class="masthead-brand">'
        f"{_svg_synergy_crest(pal)}"
        '<div class="masthead-titles">'
        '<span class="issue-tag">英雄联盟 · 车队开黑羁绊档案</span>'
        f'<div class="hero-title">{_esc(title_name)} · 开黑羁绊榜</div>'
        '<div class="hero-sub">仅统计本群已授权成员之间的同队历史战绩</div>'
        "</div></div>"
        f'<span class="stamp stamp-viridian">共 {len(teammates)} 位搭档</span>'
        "</div></section>"
        f"{spotlight_html}"
        '<section class="comic-panel">'
        '<div class="panel-head">'
        '<span class="panel-head-title">同队胜率与默契排行</span>'
        '<span class="panel-head-sub">按同队场次降序排列</span>'
        "</div>"
        f'{"".join(rows) if rows else empty_block}'
        "</section>"
        '<footer class="footer">'
        "<span>发条车队羁绊档案</span>"
        "<span>数据源自十人完整对局库</span>"
        "</footer>"
    )
    return _wrap_doc(body, pal, width=780)


# ---------------------------------------------------------------------------
# 4. Weekly Digest Card (本群近 N 日战绩周报)
# ---------------------------------------------------------------------------

def render_weekly_digest_html(payload: dict[str, Any], theme: str = _DEFAULT_THEME) -> str:
    pal = _palette(theme)
    days = int(payload.get("days", 7))
    players = payload.get("players") or []
    total_games = sum(int(p.get("games", 0)) for p in players)

    # Adaptive highlights section
    if len(players) >= 2:
        grinder = max(players, key=lambda x: int(x.get("games", 0)))
        mvp = max(players, key=lambda x: (float(x.get("winRate", 0)), float(x.get("avgKda", 0))))
        carry = max(players, key=lambda x: float(x.get("avgDamage", 0)))
        feeder = max(players, key=lambda x: int(x.get("totalDeaths", 0)))
        highlights_html = (
            '<section class="kpi-grid">'
            '<div class="kpi-box">'
            f'<div class="kpi-box-head"><span class="kpi-label">本周劳模</span>{_svg_award_icon("grinder", pal)}</div>'
            f'<div class="kpi-val-zh">{_esc(grinder.get("gameName") or "-")}</div>'
            f'<div class="kpi-sub mono">出战 {int(grinder.get("games", 0))} 场</div>'
            "</div>"
            '<div class="kpi-box">'
            f'<div class="kpi-box-head"><span class="kpi-label">大腿担当</span>{_svg_award_icon("mvp", pal)}</div>'
            f'<div class="kpi-val-zh win-txt">{_esc(mvp.get("gameName") or "-")}</div>'
            f'<div class="kpi-sub mono">胜率 {round(float(mvp.get("winRate", 0)) * 100, 1):.1f}% · KDA {float(mvp.get("avgKda", 0)):.2f}</div>'
            "</div>"
            '<div class="kpi-box">'
            f'<div class="kpi-box-head"><span class="kpi-label">输出机器</span>{_svg_award_icon("carry", pal)}</div>'
            f'<div class="kpi-val-zh cobalt-txt">{_esc(carry.get("gameName") or "-")}</div>'
            f'<div class="kpi-sub mono">场均伤害 {fmt_num_zh(carry.get("avgDamage", 0))}</div>'
            "</div>"
            '<div class="kpi-box">'
            f'<div class="kpi-box-head"><span class="kpi-label">阵亡贡献王</span>{_svg_award_icon("feeder", pal)}</div>'
            f'<div class="kpi-val-zh loss-txt">{_esc(feeder.get("gameName") or "-")}</div>'
            f'<div class="kpi-sub mono">累计阵亡 {int(feeder.get("totalDeaths", 0))} 次</div>'
            "</div>"
            "</section>"
        )
    elif len(players) == 1:
        solo = players[0]
        g = int(solo.get("games", 0))
        w = int(solo.get("wins", 0))
        l = max(0, g - w)
        wr = round(float(solo.get("winRate", 0)) * 100, 1)
        ak = float(solo.get("avgKills", 0))
        ad = float(solo.get("avgDeaths", 0))
        aa = float(solo.get("avgAssists", 0))
        highlights_html = (
            '<section class="kpi-grid">'
            '<div class="kpi-box">'
            f'<div class="kpi-box-head"><span class="kpi-label">本周出战</span>{_svg_award_icon("grinder", pal)}</div>'
            f'<div class="kpi-val">{g} 场</div>'
            f'<div class="kpi-sub mono">{w}胜 {l}负</div>'
            "</div>"
            '<div class="kpi-box">'
            f'<div class="kpi-box-head"><span class="kpi-label">本周胜率</span>{_svg_award_icon("mvp", pal)}</div>'
            f'<div class="kpi-val {"win-txt" if wr >= 50 else "loss-txt"}">{wr:.1f}%</div>'
            f'<div class="kpi-sub">唯一上榜召唤师</div>'
            "</div>"
            '<div class="kpi-box">'
            f'<div class="kpi-box-head"><span class="kpi-label">场均 KDA</span>{_svg_award_icon("carry", pal)}</div>'
            f'<div class="kpi-val">{float(solo.get("avgKda", 0)):.2f}</div>'
            f'<div class="kpi-sub mono">{ak:.1f} / {ad:.1f} / {aa:.1f}</div>'
            "</div>"
            '<div class="kpi-box">'
            f'<div class="kpi-box-head"><span class="kpi-label">输出 / 阵亡</span>{_svg_award_icon("feeder", pal)}</div>'
            f'<div class="kpi-val">{fmt_num_zh(solo.get("avgDamage", 0))}</div>'
            f'<div class="kpi-sub mono">累计阵亡 {int(solo.get("totalDeaths", 0))} 次</div>'
            "</div>"
            "</section>"
            '<div class="caption-note">【编者按】本周仅有 1 位群友在榜；其他开黑队友发送 <strong>/lol 绑定 游戏名#标签</strong> 即可解锁「本周劳模 / 大腿担当 / 阵亡贡献王」多人荣誉榜单！</div>'
        )
    else:
        highlights_html = ""

    rows = []
    for idx, p in enumerate(players[:12], start=1):
        g = int(p.get("games", 0))
        w = int(p.get("wins", 0))
        l = max(0, g - w)
        wr = round(float(p.get("winRate", 0)) * 100, 1)
        kda = float(p.get("avgKda", 0))
        ak = float(p.get("avgKills", 0))
        ad = float(p.get("avgDeaths", 0))
        aa = float(p.get("avgAssists", 0))
        dmg = fmt_num_zh(p.get("avgDamage", 0))
        deaths = int(p.get("totalDeaths", 0))
        penta = int(p.get("totalPenta", 0))
        wr_cls = "win-txt" if wr >= 50 else "loss-txt"
        bar_col = pal["viridian"] if wr >= 50 else pal["vermilion"]
        penta_html = f'<span class="pill pill-ochre pill-mini" style="margin-left:5px;">五杀×{penta}</span>' if penta > 0 else ""

        rows.append(
            '<div class="row">'
            '<div style="display:flex;align-items:center;gap:9px;min-width:0;flex:1.45;">'
            f'<span class="rank-num{" rank-1" if idx == 1 else ""}">{idx:02d}</span>'
            f'<span style="font-weight:900;font-size:12.5px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">{_esc(p.get("gameName") or "群友")}</span>'
            f"{penta_html}"
            "</div>"
            f'<div class="mono" style="width:110px;text-align:center;flex-shrink:0;"><strong>{g}场</strong> <span class="muted">({w}胜{l}负)</span></div>'
            '<div style="width:116px;flex-shrink:0;">'
            f'<div style="display:flex;justify-content:space-between;font-size:10.5px;margin-bottom:3px;"><span class="muted">胜率</span><strong class="mono {wr_cls}">{wr:.1f}%</strong></div>'
            f'<div class="ink-bar-track"><div class="ink-bar-fill" style="width:{min(100, max(0, int(round(wr))))}%;background:{bar_col};"></div></div>'
            "</div>"
            '<div style="width:118px;text-align:center;flex-shrink:0;">'
            f'<div class="mono" style="font-weight:800;">KDA {kda:.2f}</div>'
            f'<div class="mono muted" style="font-size:10px;">{ak:.1f}/{ad:.1f}/{aa:.1f}</div>'
            "</div>"
            '<div style="width:132px;text-align:right;flex-shrink:0;">'
            f'<div class="mono" style="font-weight:800;">均伤 {dmg}</div>'
            f'<div class="mono muted" style="font-size:10px;">总阵亡 {deaths} 次</div>'
            "</div>"
            "</div>"
        )

    body = (
        '<section class="comic-panel masthead">'
        '<div class="masthead-top">'
        '<div class="masthead-brand">'
        f"{_svg_gazette_crest(pal)}"
        '<div class="masthead-titles">'
        f'<span class="issue-tag">英雄联盟 · 每周战报画刊 · {_esc(_fmt_week_stamp())}</span>'
        f'<div class="hero-title">本群近 {days} 日战绩周报</div>'
        f'<div class="hero-sub">本群车队荣誉与“慈善”统计 · 累计采样 {total_games} 场对局</div>'
        "</div></div>"
        f'<span class="stamp stamp-cobalt">{len(players)} 位活跃群友</span>'
        "</div></section>"
        f"{highlights_html}"
        '<section class="comic-panel">'
        '<div class="panel-head">'
        '<span class="panel-head-title">群友活跃战绩明细</span>'
        '<span class="panel-head-sub">场次 · 胜率 · KDA · 场均伤害</span>'
        "</div>"
        f'{"".join(rows) if rows else "<div class=empty-state><div class=empty-title>本周暂无活跃对局数据</div><div class=empty-desc>开黑对局同步后将自动纳入下期周报统计。</div></div>"}'
        "</section>"
        '<footer class="footer">'
        "<span>发条每周战报画刊</span>"
        "<span>发送 /lol 隐私 关闭 可随时停止本群共享</span>"
        "</footer>"
    )
    return _wrap_doc(body, pal, width=780)


# ---------------------------------------------------------------------------
# 5. Multi-Player Comparison Card (多维战力对比雷达)
# ---------------------------------------------------------------------------

def _radar_svg(entries: list[dict[str, Any]], colors: list[str], pal: dict[str, str]) -> str:
    axes = [
        ("胜率", "win_rate", 0.75),
        ("KDA", "avg_kda", 5.0),
        ("分均伤", "avg_dpm", 2400.0),
        ("分均金", "avg_gpm", 1000.0),
        ("参团率", "avg_kp", 0.80),
        ("分均视野", "avg_vspm", 1.8),
    ]
    # Expand scale caps gracefully if any player exceeds reference ceiling
    caps = []
    for label, key, base_cap in axes:
        mx = max([base_cap] + [float(e.get(key, 0) or 0) * 1.1 for e in entries])
        caps.append((label, key, max(0.01, mx)))

    cx, cy, r_max = 148.0, 126.0, 78.0
    ink = pal["ink"]
    n = len(caps)

    def polar(i: int, frac: float) -> tuple[float, float]:
        ang = -math.pi / 2.0 + i * (2.0 * math.pi / n)
        return cx + math.cos(ang) * r_max * frac, cy + math.sin(ang) * r_max * frac

    rings = []
    for level in (1.0, 0.75, 0.5, 0.25):
        pts = " ".join(f"{polar(i, level)[0]:.1f},{polar(i, level)[1]:.1f}" for i in range(n))
        fill = pal["panel_alt"] if level == 1.0 else "none"
        sw = "1.8" if level == 1.0 else "1.0"
        stroke = ink if level == 1.0 else pal["rule"]
        rings.append(f'<polygon points="{pts}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}"/>')

    spokes = []
    labels = []
    for i, (label, _, _) in enumerate(caps):
        ex, ey = polar(i, 1.0)
        lx, ly = polar(i, 1.27)
        spokes.append(f'<line x1="{cx:.1f}" y1="{cy:.1f}" x2="{ex:.1f}" y2="{ey:.1f}" stroke="{pal["rule"]}" stroke-width="1.1"/>')
        labels.append(
            f'<text x="{lx:.1f}" y="{ly + 4:.1f}" text-anchor="middle" font-size="10.5" font-weight="800" fill="{pal["text"]}">{_esc(label)}</text>'
        )

    polys = []
    for idx, entry in enumerate(entries):
        col = colors[idx % len(colors)]
        pts_xy = []
        for i, (_, key, cap) in enumerate(caps):
            raw_v = max(0.0, float(entry.get(key, 0) or 0))
            frac = min(1.0, max(0.08, raw_v / cap)) if raw_v > 0 else 0.06
            pts_xy.append(polar(i, frac))
        pts_str = " ".join(f"{x:.1f},{y:.1f}" for x, y in pts_xy)
        polys.append(
            f'<polygon points="{pts_str}" fill="{col}" fill-opacity="0.28" stroke="{col}" stroke-width="2.4" stroke-linejoin="round"/>'
        )
        for x, y in pts_xy:
            polys.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="3" fill="{col}" stroke="{ink}" stroke-width="1.3"/>')

    return (
        '<svg width="286" height="252" viewBox="0 0 296 252" xmlns="http://www.w3.org/2000/svg">'
        f'{"".join(rings)}{"".join(spokes)}{"".join(polys)}{"".join(labels)}'
        "</svg>"
    )


def render_compare_html(payload: dict[str, Any], theme: str = _DEFAULT_THEME) -> str:
    pal = _palette(theme)
    datasets = payload.get("datasets") or []
    series_colors = [
        pal["cobalt"],
        pal["vermilion"],
        pal["viridian"],
        pal["ochre"],
        pal["plum"],
        pal["teal"],
    ]

    entries: list[dict[str, Any]] = []
    for ds in datasets[:6]:
        p = ds.get("player") or {}
        row = (ds.get("rows") or [{}])[0] or {}
        entries.append(
            {
                "name": str(p.get("gameName") or "群友"),
                "games": int(row.get("games", 0) or 0),
                "win_rate": float(row.get("win_rate", 0) or 0),
                "avg_kda": float(row.get("avg_kda", 0) or 0),
                "avg_dpm": float(row.get("avg_dpm", 0) or 0),
                "avg_gpm": float(row.get("avg_gpm", 0) or 0),
                "avg_kp": float(row.get("avg_kp", 0) or 0),
                "avg_vspm": float(row.get("avg_vspm", 0) or 0),
            }
        )

    best: dict[str, float] = {}
    if len(entries) >= 2:
        for k in ("win_rate", "avg_kda", "avg_dpm", "avg_gpm", "avg_kp", "avg_vspm"):
            best[k] = max(e[k] for e in entries)

    legend_html = "".join(
        f'<span class="legend-chip"><span class="legend-dot" style="background:{series_colors[i % len(series_colors)]};"></span>{_esc(e["name"])}</span>'
        for i, e in enumerate(entries)
    )

    tr_rows = []
    for i, e in enumerate(entries):
        col = series_colors[i % len(series_colors)]

        def td_val(key: str, text: str) -> str:
            cls = "best-cell" if (len(entries) >= 2 and e[key] >= best.get(key, 1e18) and e[key] > 0) else ""
            return f'<td class="mono {cls}">{text}</td>'

        wr_txt = f"{e['win_rate'] * 100:.1f}%"
        kda_txt = f"{e['avg_kda']:.2f}"
        kp_txt = f"{e['avg_kp'] * 100:.0f}%"
        vspm_txt = f"{e['avg_vspm']:.2f}"
        tr_rows.append(
            "<tr>"
            f'<td><span style="display:inline-flex;align-items:center;gap:6px;font-weight:900;">'
            f'<span class="legend-dot" style="background:{col};"></span>{_esc(e["name"])}</span></td>'
            f'<td class="mono">{e["games"]}场</td>'
            f'{td_val("win_rate", wr_txt)}'
            f'{td_val("avg_kda", kda_txt)}'
            f'{td_val("avg_dpm", fmt_num_zh(e["avg_dpm"]))}'
            f'{td_val("avg_gpm", fmt_num_zh(e["avg_gpm"]))}'
            f'{td_val("avg_kp", kp_txt)}'
            f'{td_val("avg_vspm", vspm_txt)}'
            "</tr>"
        )

    body = (
        '<section class="comic-panel masthead">'
        '<div class="masthead-top">'
        '<div class="masthead-brand">'
        f"{_svg_radar_crest(pal)}"
        '<div class="masthead-titles">'
        '<span class="issue-tag">英雄联盟 · 多维战力对比雷达</span>'
        '<div class="hero-title">本群召唤师横向对比</div>'
        '<div class="hero-sub">基于近期样本对局的六维核心指标对照</div>'
        "</div></div>"
        f'<span class="stamp stamp-cobalt">共 {len(entries)} 位群友</span>'
        "</div></section>"
        '<section class="compare-grid">'
        '<div class="comic-panel">'
        '<div class="panel-head"><span class="panel-head-title">六维能力雷达</span></div>'
        '<div class="radar-wrap">'
        f'{_radar_svg(entries, series_colors, pal) if entries else "<div class=muted>暂无对比数据</div>"}'
        f'<div class="legend-row">{legend_html}</div>'
        "</div></div>"
        '<div class="comic-panel" style="display:flex;flex-direction:column;justify-content:space-between;">'
        '<div>'
        '<div class="panel-head"><span class="panel-head-title">核心数据明细</span><span class="panel-head-sub">绿字为本项第一</span></div>'
        '<table class="cmp-table">'
        "<thead><tr><th>召唤师</th><th>场次</th><th>胜率</th><th>KDA</th><th>分均伤</th><th>分均金</th><th>参团</th><th>视野/分</th></tr></thead>"
        f'<tbody>{"".join(tr_rows) if tr_rows else "<tr><td colspan=8 style=text-align:center;padding:18px;>暂无可对比数据</td></tr>"}</tbody>'
        "</table></div>"
        '<div style="padding:10px 12px;border-top:1.5px dashed ' + pal["rule"] + ';background:' + pal["panel_alt"] + ';font-size:10.5px;color:' + pal["muted"] + ';line-height:1.5;">'
        "<strong>维度说明：</strong>六维雷达按近期有效对局均摊归一化；当多人对比时，每列单项第一以翠绿加粗标出。"
        "</div>"
        "</div>"
        "</section>"
        '<footer class="footer">'
        "<span>发条多维战力对比 · 群内授权数据</span>"
        "<span>点击附带链接可打开网页交互雷达</span>"
        "</footer>"
    )
    return _wrap_doc(body, pal, width=820)


# ---------------------------------------------------------------------------
# 6. Live Status Card (峡谷实时战况)
# ---------------------------------------------------------------------------

def render_live_status_html(payload: dict[str, Any], theme: str = _DEFAULT_THEME) -> str:
    pal = _palette(theme)
    active = payload.get("active") or []

    rows = []
    for a in active[:12]:
        cz, ctitle, crole = champion_info(a.get("championId"), a.get("championName"))
        qname = queue_zh(a.get("queueId"), a.get("gameMode"))
        k = int(a.get("kills", 0) or 0)
        d = int(a.get("deaths", 0) or 0)
        assists = int(a.get("assists", 0) or 0)
        elapsed = fmt_elapsed_zh(a.get("gameTimeSec", 0))
        st = live_state_zh(a.get("state"))
        role_txt = role_label_zh(crole)
        sub_txt = f"{cz}（{ctitle}）" if ctitle and ctitle != cz else cz

        rows.append(
            '<div class="row">'
            '<div style="display:flex;align-items:center;gap:9px;min-width:0;flex:1.5;">'
            f'{_svg_role_badge(crole, pal, size=30)}'
            '<div style="min-width:0;flex:1;">'
            f'<div style="font-weight:900;font-size:13px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">{_esc(a.get("gameName") or "群友")}</div>'
            f'<div class="muted" style="font-size:10.5px;margin-top:1px;">{_esc(sub_txt)} · {_esc(role_txt)} · {_esc(qname)}</div>'
            "</div></div>"
            f'<div class="mono" style="width:118px;text-align:center;font-weight:800;font-size:13px;">{k} / <span class="loss-txt">{d}</span> / {assists}</div>'
            f'<div class="mono muted" style="width:92px;text-align:center;">已打 {elapsed}</div>'
            f'<span class="pill pill-win">{_esc(st)}</span>'
            "</div>"
        )

    body = (
        '<section class="comic-panel masthead">'
        '<div class="masthead-top">'
        '<div class="masthead-brand">'
        f"{_svg_live_crest(pal)}"
        '<div class="masthead-titles">'
        '<span class="issue-tag">英雄联盟 · 峡谷实时播报</span>'
        '<div class="hero-title">本群实时对局战况</div>'
        '<div class="hero-sub">由已授权群友桌面端实时同步</div>'
        "</div></div>"
        f'<span class="stamp stamp-vermilion">{len(active)} 人激战中</span>'
        "</div></section>"
        '<section class="comic-panel">'
        '<div class="panel-head">'
        '<span class="panel-head-title">当前在战召唤师</span>'
        '<span class="panel-head-sub">英雄 · 实时 K/D/A · 已进行时长</span>'
        "</div>"
        f'{"".join(rows) if rows else "<div class=empty-state><div class=empty-title>当前暂无群友处于对局中</div><div class=empty-desc>开启桌面端同步后，开黑对局会实时显示于此。</div></div>"}'
        "</section>"
        '<footer class="footer">'
        "<span>发条实时战况播报</span>"
        "<span>仅展示开启群内共享的召唤师</span>"
        "</footer>"
    )
    return _wrap_doc(body, pal, width=760)


# ---------------------------------------------------------------------------
# 7. Universal 7-Type Custom Plugin Chart Card (Refined Editorial Ligne Claire)
# ---------------------------------------------------------------------------

_HEX_COLOR_RE = re.compile(r"^#[0-9a-fA-F]{3}(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{5})?$")

_LEGACY_COLOR_BUCKETS: dict[str, str] = {
    "#3b82f6": "cobalt",
    "#2563eb": "cobalt",
    "#6366f1": "cobalt",
    "#4f46e5": "cobalt",
    "#0ea5e9": "cobalt",
    "#38bdf8": "cobalt",
    "#60a5fa": "cobalt",
    "#2558a8": "cobalt",
    "#ef4444": "vermilion",
    "#dc2626": "vermilion",
    "#f43f5e": "vermilion",
    "#e11d48": "vermilion",
    "#ec4899": "vermilion",
    "#f87171": "vermilion",
    "#d14932": "vermilion",
    "#10b981": "sage",
    "#059669": "sage",
    "#22c55e": "sage",
    "#16a34a": "sage",
    "#34d399": "sage",
    "#27855e": "sage",
    "#f59e0b": "ochre",
    "#d97706": "ochre",
    "#eab308": "ochre",
    "#fbbf24": "ochre",
    "#d99429": "ochre",
    "#8b5cf6": "plum",
    "#7c3aed": "plum",
    "#a855f7": "plum",
    "#a78bfa": "plum",
    "#6b5597": "plum",
    "#14b8a6": "teal",
    "#06b6d4": "teal",
    "#2a8c96": "teal",
}

_VIZ_LABELS_ZH: dict[str, str] = {
    "line": "折线趋势",
    "bar": "分组柱状",
    "radar": "多维雷达",
    "pie": "环形占比",
    "scatter": "二维散点",
    "stat-card": "核心看板",
    "list": "荣誉排行",
}

_RATE_FIELDS: set[str] = {
    "win_rate",
    "kill_participation",
    "kill_participation_rate",
}


def _editorial_palette(theme: str | None = "light") -> dict[str, Any]:
    """Refined Editorial Ligne Claire v2 tokens matching src/assets/ligne-claire.ts."""
    is_dark = resolve_theme(theme) == "night"
    if is_dark:
        chart_colors = ["#6296DF", "#E5745D", "#4BB583", "#DFAA4F", "#9D88C4", "#4FB0BA"]
        return {
            "is_dark": True,
            "canvas": "#141820",
            "surface": "#1B212C",
            "surface_alt": "#202735",
            "recessed": "#10141B",
            "ink": "#3A4458",
            "ink_strong": "#54627D",
            "ink_subtle": "#283041",
            "shadow_card": "0 1px 0 rgba(0, 0, 0, 0.30)",
            "shadow_float": "3px 3px 0 rgba(0, 0, 0, 0.36)",
            "text": "#EDE7DB",
            "text_secondary": "#A7A094",
            "muted": "#726D65",
            "cobalt": "#6296DF",
            "cobalt_soft": "#1B293E",
            "vermilion": "#E5745D",
            "vermilion_soft": "#332022",
            "ochre": "#DFAA4F",
            "ochre_soft": "#2F281B",
            "sage": "#4BB583",
            "sage_soft": "#172E26",
            "plum": "#9D88C4",
            "plum_soft": "#262238",
            "teal": "#4FB0BA",
            "teal_soft": "#172D32",
            "grid_line": "#283041",
            "axis_line": "#3A4458",
            "ring_alt_a": "rgba(237, 231, 219, 0.018)",
            "ring_alt_b": "rgba(237, 231, 219, 0.042)",
            "chart_colors": chart_colors,
        }
    chart_colors = ["#2C5FA8", "#C84B31", "#2A7E5A", "#C48324", "#68528C", "#2C828C"]
    return {
        "is_dark": False,
        "canvas": "#F3EDE0",
        "surface": "#FCF9F2",
        "surface_alt": "#F6F1E5",
        "recessed": "#EAE2D2",
        "ink": "#35302A",
        "ink_strong": "#231F1B",
        "ink_subtle": "#DDD4C3",
        "shadow_card": "0 1px 0 rgba(35, 31, 27, 0.08)",
        "shadow_float": "3px 3px 0 rgba(35, 31, 27, 0.12)",
        "text": "#231F1B",
        "text_secondary": "#5B544A",
        "muted": "#8A8174",
        "cobalt": "#2C5FA8",
        "cobalt_soft": "#E8EFF8",
        "vermilion": "#C84B31",
        "vermilion_soft": "#F8E8E3",
        "ochre": "#C48324",
        "ochre_soft": "#F7EEDB",
        "sage": "#2A7E5A",
        "sage_soft": "#E4F1EA",
        "plum": "#68528C",
        "plum_soft": "#EEEAF5",
        "teal": "#2C828C",
        "teal_soft": "#E3F0F1",
        "grid_line": "#DDD4C3",
        "axis_line": "#35302A",
        "ring_alt_a": "rgba(53, 48, 42, 0.015)",
        "ring_alt_b": "rgba(53, 48, 42, 0.040)",
        "chart_colors": chart_colors,
    }


def _harmonize_color(raw: Any, ed: dict[str, Any], idx: int = 0) -> str:
    palette: list[str] = ed["chart_colors"]
    fallback = palette[idx % len(palette)]
    if not isinstance(raw, str):
        return fallback
    norm = raw.strip().lower()
    if not norm:
        return fallback
    bucket = _LEGACY_COLOR_BUCKETS.get(norm)
    if bucket:
        return str(ed[bucket])
    if _HEX_COLOR_RE.fullmatch(norm):
        return raw.strip()
    return fallback


def _safe_float(val: Any, default: float = 0.0) -> float:
    if isinstance(val, bool):
        return 1.0 if val else 0.0
    try:
        f = float(val)
        return f if math.isfinite(f) else default
    except (TypeError, ValueError):
        return default


def _text_units(text: str) -> float:
    total = 0.0
    for ch in str(text or ""):
        total += 1.0 if ord(ch) > 127 else 0.56
    return total


def _truncate_units(text: str, max_units: float) -> str:
    s = str(text or "").strip()
    if _text_units(s) <= max_units:
        return s
    out: list[str] = []
    acc = 0.0
    limit = max(1.0, max_units - 0.9)
    for ch in s:
        w = 1.0 if ord(ch) > 127 else 0.56
        if acc + w > limit:
            break
        out.append(ch)
        acc += w
    return "".join(out).rstrip() + "…"


def _wrap_svg_lines(text: str, max_units: float = 5.5, max_lines: int = 2) -> list[str]:
    s = str(text or "").strip()
    if not s:
        return ["-"]
    if _text_units(s) <= max_units:
        return [s]
    lines: list[str] = []
    buf: list[str] = []
    acc = 0.0
    for idx, ch in enumerate(s):
        w = 1.0 if ord(ch) > 127 else 0.56
        if acc + w > max_units and buf:
            lines.append("".join(buf).strip())
            if len(lines) >= max_lines - 1:
                rest = s[idx:].strip()
                lines.append(_truncate_units(rest, max_units))
                return lines
            buf = [ch]
            acc = w
        else:
            buf.append(ch)
            acc += w
    if buf:
        lines.append("".join(buf).strip())
    return lines[:max_lines] or [s]


def _fmt_metric_val(val: Any, *, field: str = "", compact: bool = False) -> str:
    if val is None:
        return "0"
    if isinstance(val, str):
        try:
            num = float(val)
        except ValueError:
            return val
    else:
        num = _safe_float(val, 0.0)
    if not math.isfinite(num):
        return "0"
    if abs(num) < 1e-9:
        num = 0.0

    f_lower = str(field or "").strip().lower()
    if f_lower in _RATE_FIELDS and 0.0 <= num <= 1.0:
        pct = num * 100.0
        return f"{pct:.0f}%" if abs(pct - round(pct)) < 0.05 else f"{pct:.1f}%"

    neg = num < 0
    a = abs(num)
    if a >= 100000:
        s = f"{a / 10000.0:.1f}万"
    elif a >= 10000:
        s = f"{a / 10000.0:.1f}万" if compact else f"{a / 10000.0:.2f}万"
    elif a >= 1000:
        s = f"{a:,.0f}" if abs(a - round(a)) < 0.05 else f"{a:,.1f}"
    elif a >= 100:
        s = f"{a:.0f}" if abs(a - round(a)) < 0.05 else f"{a:.1f}"
    elif abs(a - round(a)) < 1e-6:
        s = str(int(round(a)))
    elif compact and a >= 10:
        s = f"{a:.1f}"
    else:
        s = f"{a:.2f}".rstrip("0").rstrip(".")
    return f"-{s}" if neg and s != "0" else s


def _fmt_axis_tick(val: float, step: float) -> str:
    if not math.isfinite(val):
        return "0"
    if abs(val) < 1e-9:
        return "0"
    neg = val < 0
    a = abs(val)
    if a >= 10000:
        s = f"{a / 10000.0:.1f}万".replace(".0万", "万")
    elif a >= 1000:
        s = f"{a:,.0f}"
    elif step >= 1.0 and abs(a - round(a)) < 1e-6:
        s = str(int(round(a)))
    elif step >= 0.1:
        s = f"{a:.1f}".rstrip("0").rstrip(".")
    else:
        s = f"{a:.2f}".rstrip("0").rstrip(".")
    return f"-{s}" if neg else s


def _nice_bounds(
    values: list[float],
    *,
    force_zero: bool = True,
    pad_frac: float = 0.08,
    tick_count: int = 5,
) -> tuple[float, float, list[float], float]:
    finite = [v for v in values if math.isfinite(v)]
    if not finite:
        return 0.0, 1.0, [0.0, 0.25, 0.5, 0.75, 1.0], 0.25

    lo = min(finite)
    hi = max(finite)
    if force_zero:
        lo = min(0.0, lo)
        hi = max(0.0, hi)

    if abs(hi - lo) < 1e-9:
        if abs(hi) < 1e-9:
            lo, hi = 0.0, 1.0
        elif hi > 0:
            lo = 0.0 if force_zero else hi * 0.8
            hi = hi * 1.2
        else:
            lo = hi * 1.2
            hi = 0.0 if force_zero else hi * 0.8
    else:
        span = hi - lo
        if not (force_zero and lo == 0.0):
            lo -= span * pad_frac
        if not (force_zero and hi == 0.0):
            hi += span * pad_frac

    raw_step = (hi - lo) / max(2, tick_count - 1)
    if raw_step <= 0 or not math.isfinite(raw_step):
        raw_step = 1.0
    mag = 10.0 ** math.floor(math.log10(raw_step))
    norm = raw_step / mag
    if norm <= 1.0:
        step = 1.0 * mag
    elif norm <= 2.0:
        step = 2.0 * mag
    elif norm <= 2.5:
        step = 2.5 * mag
    elif norm <= 5.0:
        step = 5.0 * mag
    else:
        step = 10.0 * mag

    nice_min = math.floor(lo / step + 1e-9) * step
    if force_zero and min(finite) >= 0:
        nice_min = 0.0
    nice_max = math.ceil(hi / step - 1e-9) * step
    if nice_max <= nice_min:
        nice_max = nice_min + step

    ticks: list[float] = []
    cur = nice_min
    guard = 0
    while cur <= nice_max + step * 1e-4 and guard < 12:
        ticks.append(0.0 if abs(cur) < 1e-9 else cur)
        cur += step
        guard += 1
    if len(ticks) < 2:
        ticks = [nice_min, nice_max]
    return nice_min, ticks[-1], ticks, step


def _resolve_cat(
    field: str,
    value: Any,
    zh_resolver: Callable[..., Any] | None = None,
) -> tuple[str, dict[str, Any]]:
    if callable(zh_resolver):
        try:
            res = zh_resolver(field, value)
            if isinstance(res, tuple) and len(res) >= 2:
                return str(res[0]), dict(res[1] or {})
            if res is not None:
                return str(res), {}
        except Exception:
            pass
    return resolve_category_zh(field, value)


def _format_x_time(val: Any, short: bool = False) -> str:
    try:
        num = float(val)
        if num > 1e12:
            num /= 1000.0
        if num <= 0:
            return str(val)
        dt = datetime.fromtimestamp(num, tz=ZoneInfo(_SHANGHAI_TZ))
        return dt.strftime("%m-%d") if short else dt.strftime("%m-%d %H:%M")
    except Exception:
        return str(val or "")


def _infer_series(viz: dict[str, Any], query: dict[str, Any]) -> list[dict[str, Any]]:
    raw = viz.get("series")
    if isinstance(raw, list) and raw:
        out = []
        for idx, s in enumerate(raw):
            if isinstance(s, dict) and s.get("field"):
                out.append(
                    {
                        "field": str(s["field"]),
                        "name": str(s.get("name") or s["field"]),
                        "color": s.get("color"),
                        "max": s.get("max"),
                    }
                )
        if out:
            return out
    metrics = query.get("metrics") or []
    inferred = []
    for m in metrics:
        if not isinstance(m, dict):
            continue
        f = str(m.get("alias") or m.get("field") or "").strip()
        if f and f not in {"game_creation", "time"}:
            inferred.append({"field": f, "name": f, "color": None, "max": None})
    return inferred


def _svg_custom_crest(viz_type: str, ed: dict[str, Any]) -> str:
    ink = ed["ink_strong"]
    if viz_type == "line":
        bg = ed["cobalt_soft"]
        inner = (
            f'<polyline points="9,31 17,22 25,25 35,12" fill="none" stroke="{ed["cobalt"]}" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>'
            f'<circle cx="17" cy="22" r="2.6" fill="{ed["surface"]}" stroke="{ink}" stroke-width="1.4"/>'
            f'<circle cx="25" cy="25" r="2.6" fill="{ed["surface"]}" stroke="{ink}" stroke-width="1.4"/>'
            f'<circle cx="35" cy="12" r="2.6" fill="{ed["vermilion"]}" stroke="{ink}" stroke-width="1.4"/>'
        )
    elif viz_type == "bar":
        bg = ed["ochre_soft"]
        inner = (
            f'<rect x="9" y="23" width="6.5" height="12" rx="1" fill="{ed["cobalt"]}" stroke="{ink}" stroke-width="1.3"/>'
            f'<rect x="18.7" y="13" width="6.5" height="22" rx="1" fill="{ed["vermilion"]}" stroke="{ink}" stroke-width="1.3"/>'
            f'<rect x="28.5" y="18" width="6.5" height="17" rx="1" fill="{ed["sage"]}" stroke="{ink}" stroke-width="1.3"/>'
        )
    elif viz_type == "radar":
        bg = ed["sage_soft"]
        inner = (
            f'<polygon points="22,8 34,15 34,29 22,36 10,29 10,15" fill="{ed["surface"]}" stroke="{ink}" stroke-width="1.4"/>'
            f'<polygon points="22,12 31,18 28,29 22,32 14,26 15,17" fill="{ed["cobalt"]}" fill-opacity="0.35" stroke="{ed["cobalt"]}" stroke-width="1.8"/>'
        )
    elif viz_type == "pie":
        bg = ed["plum_soft"]
        inner = (
            f'<circle cx="22" cy="22" r="12" fill="{ed["cobalt"]}" stroke="{ink}" stroke-width="1.4"/>'
            f'<path d="M22,22 L22,10 A12,12 0 0,1 33.4,25.7 Z" fill="{ed["ochre"]}" stroke="{ink}" stroke-width="1.3"/>'
            f'<circle cx="22" cy="22" r="5.5" fill="{ed["surface"]}" stroke="{ink}" stroke-width="1.3"/>'
        )
    elif viz_type == "scatter":
        bg = ed["teal_soft"]
        inner = (
            f'<path d="M10 34H35M10 34V10" stroke="{ink}" stroke-width="1.4" stroke-linecap="round"/>'
            f'<circle cx="16" cy="26" r="3" fill="{ed["cobalt"]}" stroke="{ink}" stroke-width="1.2"/>'
            f'<circle cx="23" cy="20" r="3" fill="{ed["vermilion"]}" stroke="{ink}" stroke-width="1.2"/>'
            f'<circle cx="30" cy="14" r="3" fill="{ed["sage"]}" stroke="{ink}" stroke-width="1.2"/>'
            f'<circle cx="28" cy="25" r="2.6" fill="{ed["ochre"]}" stroke="{ink}" stroke-width="1.2"/>'
        )
    elif viz_type == "stat-card":
        bg = ed["cobalt_soft"]
        inner = (
            f'<rect x="9" y="10" width="11" height="10" rx="1.5" fill="{ed["surface"]}" stroke="{ink}" stroke-width="1.3"/>'
            f'<rect x="24" y="10" width="11" height="10" rx="1.5" fill="{ed["surface"]}" stroke="{ink}" stroke-width="1.3"/>'
            f'<rect x="9" y="24" width="11" height="10" rx="1.5" fill="{ed["surface"]}" stroke="{ink}" stroke-width="1.3"/>'
            f'<rect x="24" y="24" width="11" height="10" rx="1.5" fill="{ed["surface"]}" stroke="{ink}" stroke-width="1.3"/>'
            f'<line x1="9" y1="11.5" x2="20" y2="11.5" stroke="{ed["cobalt"]}" stroke-width="2.2"/>'
            f'<line x1="24" y1="11.5" x2="35" y2="11.5" stroke="{ed["vermilion"]}" stroke-width="2.2"/>'
            f'<line x1="9" y1="25.5" x2="20" y2="25.5" stroke="{ed["sage"]}" stroke-width="2.2"/>'
            f'<line x1="24" y1="25.5" x2="35" y2="25.5" stroke="{ed["ochre"]}" stroke-width="2.2"/>'
        )
    else:  # list
        bg = ed["vermilion_soft"]
        inner = (
            f'<rect x="9" y="12" width="26" height="4.5" rx="1" fill="{ed["ochre"]}" stroke="{ink}" stroke-width="1.2"/>'
            f'<rect x="9" y="20" width="20" height="4.5" rx="1" fill="{ed["cobalt"]}" stroke="{ink}" stroke-width="1.2"/>'
            f'<rect x="9" y="28" width="14" height="4.5" rx="1" fill="{ed["sage"]}" stroke="{ink}" stroke-width="1.2"/>'
        )
    return (
        '<svg width="44" height="44" viewBox="0 0 44 44" fill="none" xmlns="http://www.w3.org/2000/svg" style="flex-shrink:0;">'
        f'<rect x="1" y="1" width="42" height="42" rx="6" fill="{bg}" stroke="{ed["ink"]}" stroke-width="1.4"/>'
        f"{inner}"
        "</svg>"
    )


def _editorial_css(ed: dict[str, Any], width: int = 820) -> str:
    return f"""
    * {{ box-sizing: border-box; margin: 0; padding: 0; }}
    html, body {{
      background: {ed["canvas"]};
      color: {ed["text"]};
      font-family: "Noto Sans CJK SC", "Microsoft YaHei", "DejaVu Sans", sans-serif;
      -webkit-font-smoothing: antialiased;
    }}
    body {{ width: {width}px; padding: 0; }}
    .ed-root {{
      width: {width}px;
      background: {ed["canvas"]};
      padding: 18px;
      display: flex;
      flex-direction: column;
      gap: 12px;
    }}
    .ed-card {{
      background: {ed["surface"]};
      border: 1px solid {ed["ink"]};
      border-radius: 6px;
      box-shadow: {ed["shadow_card"]};
      overflow: hidden;
    }}
    .ed-header {{
      padding: 14px 18px;
      background: {ed["surface"]};
      display: flex;
      align-items: flex-start;
      justify-content: space-between;
      gap: 14px;
      position: relative;
    }}
    .ed-header-left {{
      display: flex;
      align-items: flex-start;
      gap: 13px;
      min-width: 0;
      flex: 1;
    }}
    .ed-titles {{ min-width: 0; flex: 1; }}
    .ed-kicker-row {{
      display: flex;
      align-items: center;
      gap: 6px;
      flex-wrap: wrap;
      margin-bottom: 5px;
    }}
    .ed-kicker {{
      display: inline-flex;
      align-items: center;
      padding: 1.5px 7px;
      border: 1px solid {ed["ink"]};
      border-radius: 3px;
      background: {ed["surface_alt"]};
      color: {ed["text_secondary"]};
      font-size: 10px;
      font-weight: 700;
      letter-spacing: 0.05em;
    }}
    .ed-kicker-accent {{
      background: {ed["cobalt_soft"]};
      color: {ed["cobalt"]};
      border-color: {ed["cobalt"]};
    }}
    .ed-title {{
      font-family: "Noto Serif CJK SC", "Noto Sans CJK SC", serif;
      font-size: 20px;
      font-weight: 800;
      line-height: 1.25;
      color: {ed["text"]};
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }}
    .ed-desc {{
      font-size: 11.5px;
      color: {ed["text_secondary"]};
      margin-top: 3px;
      line-height: 1.4;
    }}
    .ed-sub-bar {{
      padding: 8px 18px;
      background: {ed["surface_alt"]};
      border-top: 1px solid {ed["ink_subtle"]};
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 10px;
      font-size: 11px;
      color: {ed["text_secondary"]};
      font-weight: 600;
    }}
    .ed-stamp {{
      display: inline-flex;
      align-items: center;
      padding: 4px 10px;
      border: 1px solid {ed["ink"]};
      border-radius: 4px;
      background: {ed["ochre_soft"]};
      color: {ed["text"]};
      font-size: 11px;
      font-weight: 700;
      white-space: nowrap;
      flex-shrink: 0;
    }}
    .ed-stage {{
      padding: 16px 18px 14px 18px;
      background: {ed["surface"]};
    }}
    .ed-legend {{
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      justify-content: center;
      gap: 8px 12px;
      padding-top: 10px;
      margin-top: 8px;
      border-top: 1px dashed {ed["ink_subtle"]};
    }}
    .ed-leg-item {{
      display: inline-flex;
      align-items: center;
      gap: 6px;
      padding: 2.5px 8px;
      border: 1px solid {ed["ink_subtle"]};
      border-radius: 4px;
      background: {ed["surface_alt"]};
      font-size: 11px;
      font-weight: 600;
      color: {ed["text_secondary"]};
      max-width: 240px;
    }}
    .ed-leg-swatch {{
      width: 10px;
      height: 8px;
      border: 1px solid {ed["ink"]};
      border-radius: 2px;
      flex-shrink: 0;
    }}
    .ed-leg-label {{
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }}
    .ed-mono {{
      font-family: "Noto Sans Mono CJK SC", "Consolas", "DejaVu Sans Mono", monospace;
      font-variant-numeric: tabular-nums;
    }}
    .ed-stat-section {{
      display: flex;
      flex-direction: column;
      gap: 10px;
    }}
    .ed-stat-section + .ed-stat-section {{
      margin-top: 16px;
      padding-top: 14px;
      border-top: 1px dashed {ed["ink_subtle"]};
    }}
    .ed-player-head {{
      display: flex;
      align-items: center;
      gap: 8px;
      padding-bottom: 6px;
      border-bottom: 1px solid {ed["ink_subtle"]};
      font-size: 12.5px;
      font-weight: 700;
      color: {ed["text"]};
    }}
    .ed-player-dot {{
      width: 8px;
      height: 8px;
      border-radius: 50%;
      border: 1px solid {ed["ink"]};
      flex-shrink: 0;
    }}
    .ed-kpi-grid {{
      display: grid;
      gap: 12px;
    }}
    .ed-kpi-tile {{
      background: {ed["surface_alt"]};
      border: 1px solid {ed["ink_subtle"]};
      border-radius: 4px;
      overflow: hidden;
      display: flex;
      flex-direction: column;
      min-width: 0;
    }}
    .ed-kpi-accent {{
      height: 2.5px;
      width: 100%;
      flex-shrink: 0;
    }}
    .ed-kpi-body {{
      padding: 12px 14px;
      display: flex;
      flex-direction: column;
      gap: 7px;
      min-width: 0;
    }}
    .ed-kpi-label {{
      font-size: 11.5px;
      font-weight: 600;
      color: {ed["text_secondary"]};
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }}
    .ed-kpi-val {{
      font-family: "Noto Sans Mono CJK SC", "Consolas", "DejaVu Sans Mono", monospace;
      font-variant-numeric: tabular-nums;
      font-size: 25px;
      font-weight: 800;
      line-height: 1.1;
      letter-spacing: -0.02em;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }}
    .ed-list-rows {{
      display: flex;
      flex-direction: column;
    }}
    .ed-list-row {{
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 12px;
      padding: 9px 10px;
      border-bottom: 1px solid {ed["ink_subtle"]};
      border-left: 2.5px solid transparent;
    }}
    .ed-list-row:last-child {{ border-bottom: none; }}
    .ed-rank {{
      width: 24px;
      height: 21px;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      border: 1px solid {ed["ink_subtle"]};
      border-radius: 3px;
      background: {ed["surface_alt"]};
      font-family: "Noto Sans Mono CJK SC", "Consolas", monospace;
      font-size: 11px;
      font-weight: 800;
      color: {ed["muted"]};
      flex-shrink: 0;
    }}
    .ed-rank-1 {{
      background: {ed["ochre_soft"]};
      border-color: {ed["ochre"]};
      color: {ed["ochre"]};
    }}
    .ed-rank-2 {{
      border-color: {ed["ink"]};
      color: {ed["text"]};
    }}
    .ed-rank-3 {{
      background: {ed["vermilion_soft"]};
      border-color: {ed["vermilion"]};
      color: {ed["vermilion"]};
    }}
    .ed-tier-badge {{
      display: inline-flex;
      padding: 1px 6px;
      border-radius: 3px;
      font-size: 10px;
      font-weight: 700;
      border: 1px solid currentColor;
      flex-shrink: 0;
    }}
    .ed-bar-track {{
      height: 8px;
      width: 100%;
      background: {ed["recessed"]};
      border: 1px solid {ed["ink"]};
      border-radius: 2px;
      overflow: hidden;
    }}
    .ed-bar-fill {{
      height: 100%;
    }}
    .ed-radar-split {{
      display: grid;
      grid-template-columns: 388px minmax(0, 1fr);
      gap: 14px;
      align-items: center;
    }}
    .ed-radar-table {{
      width: 100%;
      border-collapse: collapse;
      font-size: 11.5px;
      border: 1px solid {ed["ink_subtle"]};
      border-radius: 4px;
      overflow: hidden;
    }}
    .ed-radar-table th {{
      background: {ed["surface_alt"]};
      border-bottom: 1px solid {ed["ink"]};
      padding: 7px 8px;
      text-align: right;
      font-size: 10.5px;
      font-weight: 700;
      color: {ed["text_secondary"]};
      white-space: nowrap;
    }}
    .ed-radar-table th:first-child {{ text-align: left; padding-left: 10px; }}
    .ed-radar-table td {{
      padding: 7px 8px;
      border-bottom: 1px solid {ed["ink_subtle"]};
      text-align: right;
      font-variant-numeric: tabular-nums;
      white-space: nowrap;
    }}
    .ed-radar-table td:first-child {{
      text-align: left;
      padding-left: 10px;
      font-weight: 600;
      color: {ed["text_secondary"]};
      max-width: 110px;
      overflow: hidden;
      text-overflow: ellipsis;
    }}
    .ed-radar-table tr:last-child td {{ border-bottom: none; }}
    .ed-best {{ font-weight: 800; color: {ed["sage"]}; }}
    .ed-pie-split {{
      display: grid;
      grid-template-columns: 316px minmax(0, 1fr);
      gap: 16px;
      align-items: center;
    }}
    .ed-pie-legend {{
      display: flex;
      flex-direction: column;
      gap: 7px;
      min-width: 0;
    }}
    .ed-pie-row {{
      display: flex;
      flex-direction: column;
      gap: 3px;
      padding: 5px 8px;
      border: 1px solid {ed["ink_subtle"]};
      border-radius: 4px;
      background: {ed["surface_alt"]};
    }}
    .ed-pie-row-top {{
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      font-size: 11.5px;
    }}
    .ed-empty {{
      padding: 36px 20px;
      text-align: center;
      border: 1px dashed {ed["ink_subtle"]};
      border-radius: 5px;
      background: {ed["surface_alt"]};
      color: {ed["muted"]};
    }}
    .ed-empty-title {{
      font-size: 14px;
      font-weight: 700;
      color: {ed["text_secondary"]};
      margin-bottom: 5px;
    }}
    .ed-empty-desc {{
      font-size: 11.5px;
      line-height: 1.5;
    }}
    .ed-footer {{
      display: flex;
      justify-content: space-between;
      align-items: center;
      font-size: 10.5px;
      font-weight: 600;
      color: {ed["muted"]};
      padding: 0 4px;
    }}
    """


def _render_legend_html(items: list[tuple[str, str]]) -> str:
    if not items:
        return ""
    chips = []
    for label, color in items[:12]:
        chips.append(
            '<span class="ed-leg-item">'
            f'<span class="ed-leg-swatch" style="background:{color};"></span>'
            f'<span class="ed-leg-label">{_esc(label)}</span>'
            "</span>"
        )
    return f'<div class="ed-legend">{"".join(chips)}</div>'


def _prepare_ordered_rows(
    rows: list[dict[str, Any]],
    viz: dict[str, Any],
    query: dict[str, Any],
) -> list[dict[str, Any]]:
    """Reverse newest-first rows into chronological left->right order when appropriate."""
    if len(rows) <= 1:
        return list(rows)
    x_cfg = viz.get("xAxis") if isinstance(viz.get("xAxis"), dict) else {}
    x_fmt = str(x_cfg.get("format") or "").strip().lower()
    if x_fmt not in {"index", "time"}:
        return list(rows)

    x_field = str(x_cfg.get("field") or "")
    sort_by = query.get("sortBy") if isinstance(query.get("sortBy"), dict) else {}
    sort_dir = str(sort_by.get("direction") or "").strip().upper()
    if x_field and all(x_field in r for r in (rows[0], rows[-1])):
        first_v = _safe_float(rows[0].get(x_field), float("nan"))
        last_v = _safe_float(rows[-1].get(x_field), float("nan"))
        if math.isfinite(first_v) and math.isfinite(last_v):
            if first_v > last_v:
                return list(reversed(rows))
            if first_v < last_v:
                return list(rows)
    if sort_dir == "ASC":
        return list(rows)
    return list(reversed(rows))


def _extract_x_labels(
    rows: list[dict[str, Any]],
    viz: dict[str, Any],
    query: dict[str, Any],
    zh_resolver: Callable[..., Any] | None = None,
) -> list[str]:
    x_cfg = viz.get("xAxis") if isinstance(viz.get("xAxis"), dict) else {}
    x_fmt = str(x_cfg.get("format") or "").strip().lower()
    x_field = str(x_cfg.get("field") or "").strip()
    cat_field = str(viz.get("categoryField") or "").strip()
    if not cat_field:
        gb = query.get("groupBy")
        if isinstance(gb, list) and gb:
            cat_field = str(gb[0])

    short_time = len(rows) > 8
    labels: list[str] = []
    for idx, r in enumerate(rows):
        if x_fmt == "index":
            labels.append(f"#{idx + 1}")
        elif x_fmt == "time" and x_field and x_field in r:
            labels.append(_format_x_time(r.get(x_field), short=short_time))
        elif cat_field and cat_field in r:
            lbl, _ = _resolve_cat(cat_field, r.get(cat_field), zh_resolver)
            labels.append(lbl)
        elif x_field and x_field in r:
            lbl, _ = _resolve_cat(x_field, r.get(x_field), zh_resolver)
            labels.append(lbl)
        else:
            labels.append(f"#{idx + 1}")
    return labels


def _render_custom_line(
    viz: dict[str, Any],
    query: dict[str, Any],
    datasets: list[dict[str, Any]],
    series_defs: list[dict[str, Any]],
    ed: dict[str, Any],
    zh_resolver: Callable[..., Any] | None,
) -> str:
    is_agg = str(viz.get("compareMode") or "").lower() == "aggregate" and len(datasets) > 1
    lines_data: list[dict[str, Any]] = []
    x_labels: list[str] = []

    if is_agg:
        x_labels = [str((ds.get("player") or {}).get("gameName") or f"玩家{i + 1}") for i, ds in enumerate(datasets)]
        for s_idx, s in enumerate(series_defs):
            col = _harmonize_color(s.get("color"), ed, s_idx)
            vals = [
                _safe_float((ds.get("rows") or [{}])[0].get(s["field"]), 0.0) if ds.get("rows") else 0.0
                for ds in datasets
            ]
            lines_data.append({"name": s["name"], "field": s["field"], "color": col, "values": vals})
    else:
        ordered_ds = [
            {
                "player": ds.get("player") or {},
                "rows": _prepare_ordered_rows(list(ds.get("rows") or []), viz, query),
            }
            for ds in datasets
            if ds.get("rows")
        ]
        if not ordered_ds:
            return '<div class="ed-empty"><div class="ed-empty-title">暂无折线趋势数据</div><div class="ed-empty-desc">当前筛选条件下未匹配到有效对局记录。</div></div>'

        max_len_ds = max(ordered_ds, key=lambda d: len(d["rows"]))
        x_labels = _extract_x_labels(max_len_ds["rows"], viz, query, zh_resolver)
        multi_p = len(ordered_ds) > 1
        multi_s = len(series_defs) > 1
        color_cursor = 0
        for p_idx, ds in enumerate(ordered_ds):
            pname = str(ds["player"].get("gameName") or f"玩家{p_idx + 1}")
            for s_idx, s in enumerate(series_defs):
                raw_col = s.get("color") if not multi_p else None
                col = _harmonize_color(raw_col, ed, color_cursor)
                color_cursor += 1
                lbl = f"{pname} · {s['name']}" if (multi_p and multi_s) else (pname if multi_p else s["name"])
                vals = [_safe_float(r.get(s["field"]), 0.0) for r in ds["rows"]]
                lines_data.append({"name": lbl, "field": s["field"], "color": col, "values": vals})

    all_vals = [v for ld in lines_data for v in ld["values"]]
    if not all_vals:
        return '<div class="ed-empty"><div class="ed-empty-title">暂无折线趋势数据</div></div>'

    y_min, y_max, y_ticks, y_step = _nice_bounds(all_vals, force_zero=min(all_vals) >= 0, pad_frac=0.10, tick_count=5)
    y_span = max(1e-9, y_max - y_min)

    w, h = 748, 326
    pad_l, pad_r, pad_t, pad_b = 64.0, 22.0, 26.0, 48.0
    pw = w - pad_l - pad_r
    ph = h - pad_t - pad_b
    n_x = max(1, len(x_labels))

    def x_at(idx: int) -> float:
        if n_x == 1:
            return pad_l + pw / 2.0
        return pad_l + (idx / float(n_x - 1)) * pw

    def y_at(v: float) -> float:
        clamped = max(y_min, min(y_max, v))
        return pad_t + ph - ((clamped - y_min) / y_span) * ph

    svg_parts: list[str] = [
        f'<rect x="{pad_l:.1f}" y="{pad_t:.1f}" width="{pw:.1f}" height="{ph:.1f}" fill="{ed["surface_alt"]}" stroke="{ed["ink_subtle"]}" stroke-width="1"/>'
    ]

    # Horizontal dashed gridlines & Y ticks
    for tv in y_ticks:
        yy = y_at(tv)
        is_zero = abs(tv) < 1e-9
        dash = "" if is_zero else ' stroke-dasharray="4 3"'
        stroke = ed["axis_line"] if is_zero else ed["grid_line"]
        svg_parts.append(f'<line x1="{pad_l:.1f}" y1="{yy:.1f}" x2="{pad_l + pw:.1f}" y2="{yy:.1f}" stroke="{stroke}" stroke-width="1"{dash}/>')
        svg_parts.append(
            f'<text x="{pad_l - 8:.1f}" y="{yy + 3.5:.1f}" text-anchor="end" font-size="10.5" font-family="Noto Sans Mono CJK SC, Consolas, monospace" fill="{ed["muted"]}">{_esc(_fmt_axis_tick(tv, y_step))}</text>'
        )

    # Axes
    svg_parts.append(f'<line x1="{pad_l:.1f}" y1="{pad_t:.1f}" x2="{pad_l:.1f}" y2="{pad_t + ph:.1f}" stroke="{ed["axis_line"]}" stroke-width="1.2"/>')
    svg_parts.append(f'<line x1="{pad_l:.1f}" y1="{pad_t + ph:.1f}" x2="{pad_l + pw:.1f}" y2="{pad_t + ph:.1f}" stroke="{ed["axis_line"]}" stroke-width="1.2"/>')

    # X ticks with smart thinning
    max_ticks = 9
    tick_step = max(1, math.ceil(n_x / max_ticks))
    shown_idxs = list(range(0, n_x, tick_step))
    if (n_x - 1) not in shown_idxs and n_x > 1:
        if len(shown_idxs) >= 2 and (n_x - 1 - shown_idxs[-1]) < tick_step * 0.6:
            shown_idxs[-1] = n_x - 1
        else:
            shown_idxs.append(n_x - 1)
    max_lbl_units = max(4.0, min(9.0, (pw / max(1, len(shown_idxs))) / 10.5))
    for i in shown_idxs:
        xx = x_at(i)
        svg_parts.append(f'<line x1="{xx:.1f}" y1="{pad_t + ph:.1f}" x2="{xx:.1f}" y2="{pad_t + ph + 4:.1f}" stroke="{ed["axis_line"]}" stroke-width="1"/>')
        lbl = _truncate_units(x_labels[i], max_lbl_units)
        svg_parts.append(
            f'<text x="{xx:.1f}" y="{pad_t + ph + 18:.1f}" text-anchor="middle" font-size="10.5" fill="{ed["muted"]}" font-weight="600">{_esc(lbl)}</text>'
        )

    # Soft area wash + polylines + ink-ringed dots
    base_y = y_at(0.0 if y_min <= 0.0 <= y_max else y_min)
    show_area = len(lines_data) <= 2
    show_val_labels = len(lines_data) == 1 and n_x <= 10
    for ld in lines_data:
        vals = ld["values"]
        if not vals:
            continue
        col = ld["color"]
        pts = [(x_at(i), y_at(v)) for i, v in enumerate(vals[:n_x])]
        if len(pts) >= 2:
            poly = " ".join(f"{x:.1f},{y:.1f}" for x, y in pts)
            if show_area:
                area = f"{pts[0][0]:.1f},{base_y:.1f} {poly} {pts[-1][0]:.1f},{base_y:.1f}"
                svg_parts.append(f'<polygon points="{area}" fill="{col}" fill-opacity="0.11"/>')
            svg_parts.append(
                f'<polyline points="{poly}" fill="none" stroke="{col}" stroke-width="2.2" stroke-linejoin="round" stroke-linecap="round"/>'
            )
        if len(pts) <= 24 or len(pts) == 1:
            r = 5.0 if len(pts) == 1 else 3.8
            for idx, (px, py) in enumerate(pts):
                svg_parts.append(
                    f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{r:.1f}" fill="{col}" stroke="{ed["ink"]}" stroke-width="1.2"/>'
                )
                if show_val_labels or len(pts) == 1:
                    val_txt = _fmt_metric_val(vals[idx], field=ld["field"], compact=True)
                    ly = max(pad_t + 11.0, py - 9.0)
                    svg_parts.append(
                        f'<text x="{px:.1f}" y="{ly:.1f}" text-anchor="middle" font-size="10" font-weight="700" font-family="Noto Sans Mono CJK SC, Consolas, monospace" fill="{ed["text"]}">{_esc(val_txt)}</text>'
                    )

    svg = f'<svg width="100%" viewBox="0 0 {w} {h}" xmlns="http://www.w3.org/2000/svg">{"".join(svg_parts)}</svg>'
    legend = _render_legend_html([(ld["name"], ld["color"]) for ld in lines_data])
    return svg + legend


def _render_custom_bar(
    viz: dict[str, Any],
    query: dict[str, Any],
    datasets: list[dict[str, Any]],
    series_defs: list[dict[str, Any]],
    ed: dict[str, Any],
    zh_resolver: Callable[..., Any] | None,
) -> str:
    is_agg = str(viz.get("compareMode") or "").lower() == "aggregate" and len(datasets) > 1
    categories: list[str] = []
    bar_series: list[dict[str, Any]] = []

    if is_agg:
        categories = [str((ds.get("player") or {}).get("gameName") or f"玩家{i + 1}") for i, ds in enumerate(datasets)]
        for s_idx, s in enumerate(series_defs):
            col = _harmonize_color(s.get("color"), ed, s_idx)
            vals = [
                _safe_float((ds.get("rows") or [{}])[0].get(s["field"]), 0.0) if ds.get("rows") else 0.0
                for ds in datasets
            ]
            bar_series.append({"name": s["name"], "field": s["field"], "color": col, "values": vals})
    else:
        non_empty = [ds for ds in datasets if ds.get("rows")]
        if not non_empty:
            return '<div class="ed-empty"><div class="ed-empty-title">暂无柱状图数据</div><div class="ed-empty-desc">当前筛选条件下未匹配到有效对局记录。</div></div>'

        if len(non_empty) == 1:
            p0_name = str((non_empty[0].get("player") or {}).get("gameName") or "召唤师")
            rows = _prepare_ordered_rows(list(non_empty[0]["rows"]), viz, query)[:14]
            x_cfg = viz.get("xAxis") if isinstance(viz.get("xAxis"), dict) else {}
            has_cat = bool(viz.get("categoryField") or query.get("groupBy") or x_cfg.get("field"))
            categories = (
                [p0_name]
                if (len(rows) == 1 and not has_cat)
                else _extract_x_labels(rows, viz, query, zh_resolver)
            )
            for s_idx, s in enumerate(series_defs):
                col = _harmonize_color(s.get("color"), ed, s_idx)
                vals = [_safe_float(r.get(s["field"]), 0.0) for r in rows]
                bar_series.append({"name": s["name"], "field": s["field"], "color": col, "values": vals})
        else:
            # Unified category union across players (capped to 10 categories for crisp legibility)
            cat_order: list[str] = []
            ds_maps: list[tuple[str, dict[str, dict[str, Any]]]] = []
            for p_idx, ds in enumerate(non_empty[:6]):
                pname = str((ds.get("player") or {}).get("gameName") or f"玩家{p_idx + 1}")
                rows = _prepare_ordered_rows(list(ds["rows"]), viz, query)[:12]
                lbls = _extract_x_labels(rows, viz, query, zh_resolver)
                rmap: dict[str, dict[str, Any]] = {}
                for lbl, r in zip(lbls, rows):
                    if lbl not in rmap:
                        rmap[lbl] = r
                    if lbl not in cat_order:
                        cat_order.append(lbl)
                ds_maps.append((pname, rmap))
            categories = cat_order[:10]
            multi_s = len(series_defs) > 1
            color_cursor = 0
            for pname, rmap in ds_maps:
                for s in series_defs:
                    col = _harmonize_color(None, ed, color_cursor)
                    color_cursor += 1
                    lbl = f"{pname} · {s['name']}" if multi_s else pname
                    vals = [_safe_float((rmap.get(c) or {}).get(s["field"]), 0.0) for c in categories]
                    bar_series.append({"name": lbl, "field": s["field"], "color": col, "values": vals})

    all_vals = [v for bs in bar_series for v in bs["values"]]
    if not categories or not all_vals:
        return '<div class="ed-empty"><div class="ed-empty-title">暂无柱状图数据</div></div>'

    y_min, y_max, y_ticks, y_step = _nice_bounds(all_vals, force_zero=True, pad_frac=0.14, tick_count=5)
    y_span = max(1e-9, y_max - y_min)

    w, h = 748, 344
    pad_l, pad_r, pad_t, pad_b = 64.0, 20.0, 28.0, 58.0
    pw = w - pad_l - pad_r
    ph = h - pad_t - pad_b

    def y_at(v: float) -> float:
        clamped = max(y_min, min(y_max, v))
        return pad_t + ph - ((clamped - y_min) / y_span) * ph

    y_zero = y_at(0.0)
    svg_parts: list[str] = [
        f'<rect x="{pad_l:.1f}" y="{pad_t:.1f}" width="{pw:.1f}" height="{ph:.1f}" fill="{ed["surface_alt"]}" stroke="{ed["ink_subtle"]}" stroke-width="1"/>'
    ]

    for tv in y_ticks:
        yy = y_at(tv)
        is_zero = abs(tv) < 1e-9
        dash = "" if is_zero else ' stroke-dasharray="4 3"'
        stroke = ed["axis_line"] if is_zero else ed["grid_line"]
        svg_parts.append(f'<line x1="{pad_l:.1f}" y1="{yy:.1f}" x2="{pad_l + pw:.1f}" y2="{yy:.1f}" stroke="{stroke}" stroke-width="1"{dash}/>')
        svg_parts.append(
            f'<text x="{pad_l - 8:.1f}" y="{yy + 3.5:.1f}" text-anchor="end" font-size="10.5" font-family="Noto Sans Mono CJK SC, Consolas, monospace" fill="{ed["muted"]}">{_esc(_fmt_axis_tick(tv, y_step))}</text>'
        )

    svg_parts.append(f'<line x1="{pad_l:.1f}" y1="{pad_t:.1f}" x2="{pad_l:.1f}" y2="{pad_t + ph:.1f}" stroke="{ed["axis_line"]}" stroke-width="1.2"/>')
    svg_parts.append(f'<line x1="{pad_l:.1f}" y1="{pad_t + ph:.1f}" x2="{pad_l + pw:.1f}" y2="{pad_t + ph:.1f}" stroke="{ed["axis_line"]}" stroke-width="1.2"/>')

    n_cats = len(categories)
    n_bars = len(bar_series)
    cat_w = pw / float(n_cats)
    bar_gap = 3.0 if n_bars > 1 else 0.0
    max_group_w = cat_w * 0.74
    bar_w = max(5.0, min(42.0, (max_group_w - bar_gap * (n_bars - 1)) / float(max(1, n_bars))))
    group_w = bar_w * n_bars + bar_gap * max(0, n_bars - 1)
    show_bar_labels = (bar_w >= 18.0) and (n_cats * n_bars <= 24)
    single_series_multicolor = (n_bars == 1) and (not is_agg) and (not series_defs[0].get("color"))

    max_cat_units = max(3.5, min(7.5, (cat_w - 6.0) / 10.5))
    for c_idx, cat_name in enumerate(categories):
        cx = pad_l + (c_idx + 0.5) * cat_w
        start_x = cx - group_w / 2.0

        for b_idx, bs in enumerate(bar_series):
            val = bs["values"][c_idx] if c_idx < len(bs["values"]) else 0.0
            bx = start_x + b_idx * (bar_w + bar_gap)
            yv = y_at(val)
            top_y = min(yv, y_zero)
            bh = abs(y_zero - yv)
            fill_col = ed["chart_colors"][c_idx % len(ed["chart_colors"])] if single_series_multicolor else bs["color"]
            if bh >= 0.5:
                svg_parts.append(
                    f'<rect x="{bx:.1f}" y="{top_y:.1f}" width="{bar_w:.1f}" height="{bh:.1f}" rx="2" fill="{fill_col}" stroke="{ed["ink"]}" stroke-width="1"/>'
                )
            if show_bar_labels and (abs(val) > 1e-9 or n_cats <= 8):
                vtxt = _fmt_metric_val(val, field=bs["field"], compact=True)
                ly = max(pad_t + 10.0, top_y - 5.0) if val >= 0 else min(pad_t + ph - 4.0, top_y + bh + 11.0)
                svg_parts.append(
                    f'<text x="{bx + bar_w / 2.0:.1f}" y="{ly:.1f}" text-anchor="middle" font-size="9.5" font-weight="700" font-family="Noto Sans Mono CJK SC, Consolas, monospace" fill="{ed["text_secondary"]}">{_esc(vtxt)}</text>'
                )

        # Wrapped X category label (1-2 lines, zero clipping)
        lines = _wrap_svg_lines(cat_name, max_units=max_cat_units, max_lines=2)
        base_lbl_y = pad_t + ph + 16.0
        for l_idx, ltxt in enumerate(lines):
            svg_parts.append(
                f'<text x="{cx:.1f}" y="{base_lbl_y + l_idx * 13.5:.1f}" text-anchor="middle" font-size="10.5" font-weight="600" fill="{ed["text_secondary"]}">{_esc(ltxt)}</text>'
            )

    svg = f'<svg width="100%" viewBox="0 0 {w} {h}" xmlns="http://www.w3.org/2000/svg">{"".join(svg_parts)}</svg>'
    legend_items = [(bs["name"], bs["color"]) for bs in bar_series] if (n_bars > 1 or not single_series_multicolor) else []
    return svg + _render_legend_html(legend_items)


def _render_custom_radar(
    viz: dict[str, Any],
    query: dict[str, Any],
    datasets: list[dict[str, Any]],
    series_defs: list[dict[str, Any]],
    ed: dict[str, Any],
) -> str:
    non_empty = [ds for ds in datasets if ds.get("rows")][:6]
    if not non_empty or not series_defs:
        return '<div class="ed-empty"><div class="ed-empty-title">暂无雷达图数据</div><div class="ed-empty-desc">需要至少一位玩家及多个指标维度。</div></div>'

    # If fewer than 3 indicators, render graceful horizontal bar comparison instead of degenerate 2-axis polygon
    if len(series_defs) < 3:
        return _render_custom_bar(
            {**viz, "compareMode": "aggregate" if len(non_empty) > 1 else "overlay"},
            query,
            non_empty,
            series_defs,
            ed,
            None,
        )

    # Compute caps per indicator matching engine.ts
    indicators: list[dict[str, Any]] = []
    for s in series_defs:
        vals = [_safe_float((ds["rows"][0] or {}).get(s["field"]), 0.0) for ds in non_empty]
        actual_max = max([0.0] + vals)
        cfg_max = _safe_float(s.get("max"), 0.0) if s.get("max") is not None else 0.0
        if cfg_max > 0:
            cap = math.ceil(actual_max * 1.1) if actual_max > cfg_max else cfg_max
        else:
            cap = actual_max * 1.15 if actual_max > 0 else 1.0
        indicators.append({"field": s["field"], "name": s["name"], "cap": max(1e-6, float(cap)), "vals": vals})

    stacked = len(non_empty) > 4
    w, h = (748, 336) if stacked else (388, 336)
    cx, cy = w / 2.0, h / 2.0
    r_max = 104.0 if stacked else 96.0
    n = len(indicators)

    def polar(i: int, frac: float) -> tuple[float, float]:
        ang = -math.pi / 2.0 + i * (2.0 * math.pi / n)
        return cx + math.cos(ang) * r_max * frac, cy + math.sin(ang) * r_max * frac

    svg_parts: list[str] = []
    # Concentric dashed rings + subtle alternating editorial wash
    levels = [1.0, 0.75, 0.5, 0.25]
    for l_idx, lvl in enumerate(levels):
        pts = " ".join(f"{polar(i, lvl)[0]:.1f},{polar(i, lvl)[1]:.1f}" for i in range(n))
        fill = ed["ring_alt_b"] if l_idx % 2 == 0 else ed["ring_alt_a"]
        stroke = ed["ink"] if lvl == 1.0 else ed["grid_line"]
        sw = "1.2" if lvl == 1.0 else "1"
        dash = "" if lvl == 1.0 else ' stroke-dasharray="4 3"'
        svg_parts.append(f'<polygon points="{pts}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}"{dash}/>')

    # Radial spokes
    for i in range(n):
        ex, ey = polar(i, 1.0)
        svg_parts.append(f'<line x1="{cx:.1f}" y1="{cy:.1f}" x2="{ex:.1f}" y2="{ey:.1f}" stroke="{ed["grid_line"]}" stroke-width="1"/>')

    # Player polygons
    player_colors = [ed["chart_colors"][i % len(ed["chart_colors"])] for i in range(len(non_empty))]
    for p_idx, ds in enumerate(non_empty):
        col = player_colors[p_idx]
        pts_xy: list[tuple[float, float]] = []
        for i, ind in enumerate(indicators):
            raw_v = max(0.0, ind["vals"][p_idx])
            frac = min(1.0, max(0.06, raw_v / ind["cap"])) if raw_v > 0 else 0.05
            pts_xy.append(polar(i, frac))
        pts_str = " ".join(f"{x:.1f},{y:.1f}" for x, y in pts_xy)
        svg_parts.append(
            f'<polygon points="{pts_str}" fill="{col}" fill-opacity="0.16" stroke="{col}" stroke-width="2.2" stroke-linejoin="round"/>'
        )
        for px, py in pts_xy:
            svg_parts.append(
                f'<circle cx="{px:.1f}" cy="{py:.1f}" r="3.4" fill="{col}" stroke="{ed["ink"]}" stroke-width="1.2"/>'
            )

    # Wrapped non-clipping Chinese indicator labels
    for i, ind in enumerate(indicators):
        ang = -math.pi / 2.0 + i * (2.0 * math.pi / n)
        ca, sa = math.cos(ang), math.sin(ang)
        lx = cx + ca * (r_max + 15.0)
        ly = cy + sa * (r_max + 15.0)
        if abs(ca) < 0.22:
            anchor = "middle"
            ly += -6.0 if sa < 0 else 10.0
        elif ca > 0:
            anchor = "start"
            lx += 3.0
        else:
            anchor = "end"
            lx -= 3.0

        lines = _wrap_svg_lines(ind["name"], max_units=5.2, max_lines=2)
        start_y = ly - (len(lines) - 1) * 6.5
        for l_idx, ltxt in enumerate(lines):
            svg_parts.append(
                f'<text x="{lx:.1f}" y="{start_y + l_idx * 13.5:.1f}" text-anchor="{anchor}" font-size="10.5" font-weight="700" fill="{ed["text_secondary"]}">{_esc(ltxt)}</text>'
            )

    radar_svg = f'<svg width="100%" viewBox="0 0 {w} {h}" xmlns="http://www.w3.org/2000/svg">{"".join(svg_parts)}</svg>'

    # Companion editorial metric table
    p_headers = "".join(
        f'<th><span style="display:inline-flex;align-items:center;gap:4px;">'
        f'<span style="display:inline-block;width:7px;height:7px;border-radius:1.5px;border:1px solid {ed["ink"]};background:{player_colors[i]};"></span>'
        f'{_esc(_truncate_units(str((ds.get("player") or {}).get("gameName") or f"玩家{i + 1}"), 5.5))}</span></th>'
        for i, ds in enumerate(non_empty)
    )
    t_rows = []
    for ind in indicators:
        best_v = max(ind["vals"]) if len(non_empty) > 1 else None
        cells = []
        for v in ind["vals"]:
            is_best = best_v is not None and v >= best_v - 1e-9 and v > 0
            cls = "ed-mono ed-best" if is_best else "ed-mono"
            cells.append(f'<td class="{cls}">{_esc(_fmt_metric_val(v, field=ind["field"], compact=True))}</td>')
        t_rows.append(f'<tr><td>{_esc(ind["name"])}</td>{"".join(cells)}</tr>')

    table_html = (
        '<table class="ed-radar-table">'
        f"<thead><tr><th>维度指标</th>{p_headers}</tr></thead>"
        f'<tbody>{"".join(t_rows)}</tbody>'
        "</table>"
    )
    legend = _render_legend_html(
        [(str((ds.get("player") or {}).get("gameName") or f"玩家{i + 1}"), player_colors[i]) for i, ds in enumerate(non_empty)]
    )

    if stacked:
        return f'<div>{radar_svg}</div><div style="margin-top:10px;">{table_html}</div>{legend}'
    return (
        '<div class="ed-radar-split">'
        f"<div>{radar_svg}</div>"
        f'<div style="min-width:0;">{table_html}</div>'
        "</div>"
        f"{legend}"
    )


def _render_single_pie_block(
    slices_raw: list[tuple[str, float]],
    metric_name: str,
    metric_field: str,
    ed: dict[str, Any],
) -> str:
    if not slices_raw:
        return '<div class="ed-empty"><div class="ed-empty-title">暂无有效正值占比数据</div><div class="ed-empty-desc">所有分项数值均为 0 或无匹配记录。</div></div>'

    ordered = sorted(slices_raw, key=lambda kv: kv[1], reverse=True)
    if len(ordered) > 8:
        tail_sum = sum(v for _, v in ordered[7:])
        slices = ordered[:7] + [("其他", tail_sum)]
    else:
        slices = ordered

    total = sum(v for _, v in slices)
    if total <= 0:
        return '<div class="ed-empty"><div class="ed-empty-title">暂无有效占比数据</div></div>'

    w, h = 316, 286
    cx, cy = 158.0, 143.0
    r_out, r_in = 108.0, 56.0
    svg_parts: list[str] = []

    if len(slices) == 1:
        col = ed["chart_colors"][0]
        svg_parts.append(f'<circle cx="{cx:.1f}" cy="{cy:.1f}" r="{r_out:.1f}" fill="{col}" stroke="{ed["ink"]}" stroke-width="1.2"/>')
        svg_parts.append(f'<circle cx="{cx:.1f}" cy="{cy:.1f}" r="{r_in:.1f}" fill="{ed["surface"]}" stroke="{ed["ink"]}" stroke-width="1.2"/>')
    else:
        angle = -math.pi / 2.0
        for idx, (_, val) in enumerate(slices):
            frac = val / total
            sweep = frac * 2.0 * math.pi
            a1 = angle
            a2 = angle + sweep
            angle = a2
            large = 1 if sweep > math.pi else 0
            x1_o, y1_o = cx + math.cos(a1) * r_out, cy + math.sin(a1) * r_out
            x2_o, y2_o = cx + math.cos(a2) * r_out, cy + math.sin(a2) * r_out
            x2_i, y2_i = cx + math.cos(a2) * r_in, cy + math.sin(a2) * r_in
            x1_i, y1_i = cx + math.cos(a1) * r_in, cy + math.sin(a1) * r_in
            d_path = (
                f"M {x1_o:.2f} {y1_o:.2f} "
                f"A {r_out:.2f} {r_out:.2f} 0 {large} 1 {x2_o:.2f} {y2_o:.2f} "
                f"L {x2_i:.2f} {y2_i:.2f} "
                f"A {r_in:.2f} {r_in:.2f} 0 {large} 0 {x1_i:.2f} {y1_i:.2f} Z"
            )
            col = ed["chart_colors"][idx % len(ed["chart_colors"])]
            svg_parts.append(f'<path d="{d_path}" fill="{col}" stroke="{ed["ink"]}" stroke-width="1.2" stroke-linejoin="round"/>')

    center_lbl = _truncate_units(metric_name, 6.0)
    svg_parts.append(
        f'<text x="{cx:.1f}" y="{cy - 6:.1f}" text-anchor="middle" font-size="10.5" font-weight="600" fill="{ed["muted"]}">{_esc(center_lbl)}</text>'
    )
    svg_parts.append(
        f'<text x="{cx:.1f}" y="{cy + 15:.1f}" text-anchor="middle" font-size="17" font-weight="800" font-family="Noto Sans Mono CJK SC, Consolas, monospace" fill="{ed["text"]}">{_esc(_fmt_metric_val(total, field=metric_field, compact=True))}</text>'
    )

    pie_svg = f'<svg width="100%" viewBox="0 0 {w} {h}" xmlns="http://www.w3.org/2000/svg">{"".join(svg_parts)}</svg>'

    leg_rows = []
    for idx, (name, val) in enumerate(slices):
        col = ed["chart_colors"][idx % len(ed["chart_colors"])]
        pct = (val / total) * 100.0
        leg_rows.append(
            '<div class="ed-pie-row">'
            '<div class="ed-pie-row-top">'
            '<span style="display:inline-flex;align-items:center;gap:7px;min-width:0;flex:1;">'
            f'<span class="ed-leg-swatch" style="background:{col};"></span>'
            f'<span style="font-weight:700;color:{ed["text"]};overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">{_esc(name)}</span>'
            "</span>"
            f'<span class="ed-mono" style="font-weight:700;color:{ed["text"]};flex-shrink:0;">{_esc(_fmt_metric_val(val, field=metric_field, compact=True))}'
            f' <span style="color:{ed["muted"]};font-weight:600;">({pct:.1f}%)</span></span>'
            "</div>"
            f'<div class="ed-bar-track" style="height:5px;"><div class="ed-bar-fill" style="width:{min(100.0, max(1.5, pct)):.1f}%;background:{col};"></div></div>'
            "</div>"
        )

    return (
        '<div class="ed-pie-split">'
        f"<div>{pie_svg}</div>"
        f'<div class="ed-pie-legend">{"".join(leg_rows)}</div>'
        "</div>"
    )


def _render_custom_pie(
    viz: dict[str, Any],
    query: dict[str, Any],
    datasets: list[dict[str, Any]],
    series_defs: list[dict[str, Any]],
    ed: dict[str, Any],
    zh_resolver: Callable[..., Any] | None,
) -> str:
    if not datasets or not series_defs:
        return '<div class="ed-empty"><div class="ed-empty-title">暂无占比图数据</div></div>'

    s0 = series_defs[0]
    is_agg = str(viz.get("compareMode") or "").lower() == "aggregate" and len(datasets) > 1

    if is_agg:
        raw_slices: list[tuple[str, float]] = []
        for idx, ds in enumerate(datasets):
            pname = str((ds.get("player") or {}).get("gameName") or f"玩家{idx + 1}")
            val = _safe_float((ds.get("rows") or [{}])[0].get(s0["field"]), 0.0) if ds.get("rows") else 0.0
            if val > 0:
                raw_slices.append((pname, val))
        return _render_single_pie_block(raw_slices, s0["name"], s0["field"], ed)

    cat_field = str(viz.get("categoryField") or "").strip()
    if not cat_field:
        gb = query.get("groupBy")
        if isinstance(gb, list) and gb:
            cat_field = str(gb[0])

    non_empty = [ds for ds in datasets if ds.get("rows")][:3]
    if not non_empty:
        return '<div class="ed-empty"><div class="ed-empty-title">暂无有效正值占比数据</div></div>'

    sections = []
    for p_idx, ds in enumerate(non_empty):
        pname = str((ds.get("player") or {}).get("gameName") or f"玩家{p_idx + 1}")
        pcol = ed["chart_colors"][p_idx % len(ed["chart_colors"])]
        slices_raw: list[tuple[str, float]] = []
        for r in ds["rows"]:
            val = _safe_float(r.get(s0["field"]), 0.0)
            if val <= 0:
                continue
            lbl, _ = _resolve_cat(cat_field, r.get(cat_field), zh_resolver) if cat_field else (str(r.get("name") or "项"), {})
            slices_raw.append((lbl, val))
        head = (
            f'<div class="ed-player-head"><span class="ed-player-dot" style="background:{pcol};"></span><span>{_esc(pname)}</span></div>'
            if len(non_empty) > 1
            else ""
        )
        sections.append(f'<div class="ed-stat-section">{head}{_render_single_pie_block(slices_raw, s0["name"], s0["field"], ed)}</div>')
    return "".join(sections)


def _render_custom_scatter(
    viz: dict[str, Any],
    query: dict[str, Any],
    datasets: list[dict[str, Any]],
    series_defs: list[dict[str, Any]],
    ed: dict[str, Any],
) -> str:
    x_cfg = viz.get("xAxis") if isinstance(viz.get("xAxis"), dict) else {}
    y_cfg = viz.get("yAxis") if isinstance(viz.get("yAxis"), dict) else {}
    metrics = query.get("metrics") or []
    x_field = str(x_cfg.get("field") or (metrics[0].get("alias") or metrics[0].get("field") if len(metrics) >= 1 and isinstance(metrics[0], dict) else ""))
    y_field = str(y_cfg.get("field") or (metrics[1].get("alias") or metrics[1].get("field") if len(metrics) >= 2 and isinstance(metrics[1], dict) else (series_defs[0]["field"] if series_defs else "")))

    _SCATTER_AXIS_ZH: dict[str, str] = {
        "control_wards_placed": "放置控制守卫（真眼）",
        "stealth_wards_placed": "放置隐形守卫（假眼）",
        "wards_placed": "放置守卫",
        "wards_killed": "摧毁守卫",
        "vision_score": "视野得分",
        "vision_score_per_minute": "分均视野得分",
        "kda": "KDA",
        "calc_kda": "KDA",
        "kills": "击杀",
        "deaths": "阵亡",
        "assists": "助攻",
        "gold_earned": "获取金币",
        "gold_per_minute": "分均金币",
        "damage_per_minute": "分均英雄伤害",
        "total_damage_dealt_to_champions": "对英雄总伤害",
        "total_damage_taken": "总承受伤害",
        "damage_gold_efficiency": "伤害转化率",
        "kill_participation": "参团率",
        "kill_participation_rate": "参团率",
        "game_duration": "对局时长（秒）",
    }

    def _axis_label_for(alias_or_field: str) -> str:
        for m in metrics:
            if not isinstance(m, dict):
                continue
            if m.get("alias") == alias_or_field or m.get("field") == alias_or_field:
                raw_f = str(m.get("field") or "")
                if raw_f in _SCATTER_AXIS_ZH:
                    return _SCATTER_AXIS_ZH[raw_f]
        return _SCATTER_AXIS_ZH.get(alias_or_field, alias_or_field)

    x_title = str(x_cfg.get("name") or _axis_label_for(x_field) or "X 轴")
    y_title = str(
        y_cfg.get("name")
        or _axis_label_for(y_field)
        or (series_defs[0]["name"] if series_defs and series_defs[0]["field"] == y_field else y_field)
        or "Y 轴"
    )

    groups: list[dict[str, Any]] = []
    all_x: list[float] = []
    all_y: list[float] = []
    for p_idx, ds in enumerate(datasets[:8]):
        rows = ds.get("rows") or []
        if not rows:
            continue
        pname = str((ds.get("player") or {}).get("gameName") or f"玩家{p_idx + 1}")
        col = _harmonize_color(series_defs[0].get("color") if len(datasets) == 1 and series_defs else None, ed, p_idx)
        pts = []
        for r in rows[:120]:
            xv = _safe_float(r.get(x_field), float("nan"))
            yv = _safe_float(r.get(y_field), float("nan"))
            if math.isfinite(xv) and math.isfinite(yv):
                pts.append((xv, yv))
                all_x.append(xv)
                all_y.append(yv)
        if pts:
            groups.append({"name": pname, "color": col, "pts": pts})

    if not groups or not all_x:
        return '<div class="ed-empty"><div class="ed-empty-title">暂无散点分布数据</div><div class="ed-empty-desc">当前筛选条件下未匹配到有效坐标点。</div></div>'

    x_min, x_max, x_ticks, x_step = _nice_bounds(all_x, force_zero=False, pad_frac=0.14, tick_count=5)
    y_min, y_max, y_ticks, y_step = _nice_bounds(all_y, force_zero=False, pad_frac=0.14, tick_count=5)
    x_span = max(1e-9, x_max - x_min)
    y_span = max(1e-9, y_max - y_min)

    w, h = 748, 344
    pad_l, pad_r, pad_t, pad_b = 68.0, 28.0, 32.0, 54.0
    pw = w - pad_l - pad_r
    ph = h - pad_t - pad_b

    def x_at(v: float) -> float:
        return pad_l + ((v - x_min) / x_span) * pw

    def y_at(v: float) -> float:
        return pad_t + ph - ((v - y_min) / y_span) * ph

    svg_parts: list[str] = [
        f'<rect x="{pad_l:.1f}" y="{pad_t:.1f}" width="{pw:.1f}" height="{ph:.1f}" fill="{ed["surface_alt"]}" stroke="{ed["ink_subtle"]}" stroke-width="1"/>'
    ]

    # Gridlines & ticks
    for tv in y_ticks:
        yy = y_at(tv)
        svg_parts.append(f'<line x1="{pad_l:.1f}" y1="{yy:.1f}" x2="{pad_l + pw:.1f}" y2="{yy:.1f}" stroke="{ed["grid_line"]}" stroke-width="1" stroke-dasharray="4 3"/>')
        svg_parts.append(
            f'<text x="{pad_l - 8:.1f}" y="{yy + 3.5:.1f}" text-anchor="end" font-size="10.5" font-family="Noto Sans Mono CJK SC, Consolas, monospace" fill="{ed["muted"]}">{_esc(_fmt_axis_tick(tv, y_step))}</text>'
        )
    for tv in x_ticks:
        xx = x_at(tv)
        svg_parts.append(f'<line x1="{xx:.1f}" y1="{pad_t:.1f}" x2="{xx:.1f}" y2="{pad_t + ph:.1f}" stroke="{ed["grid_line"]}" stroke-width="1" stroke-dasharray="4 3"/>')
        svg_parts.append(
            f'<text x="{xx:.1f}" y="{pad_t + ph + 17:.1f}" text-anchor="middle" font-size="10.5" font-family="Noto Sans Mono CJK SC, Consolas, monospace" fill="{ed["muted"]}">{_esc(_fmt_axis_tick(tv, x_step))}</text>'
        )

    # Axis lines & titles
    svg_parts.append(f'<line x1="{pad_l:.1f}" y1="{pad_t:.1f}" x2="{pad_l:.1f}" y2="{pad_t + ph:.1f}" stroke="{ed["axis_line"]}" stroke-width="1.2"/>')
    svg_parts.append(f'<line x1="{pad_l:.1f}" y1="{pad_t + ph:.1f}" x2="{pad_l + pw:.1f}" y2="{pad_t + ph:.1f}" stroke="{ed["axis_line"]}" stroke-width="1.2"/>')
    svg_parts.append(
        f'<text x="{pad_l:.1f}" y="{pad_t - 11:.1f}" text-anchor="start" font-size="11" font-weight="700" fill="{ed["text_secondary"]}">↑ {_esc(_truncate_units(y_title, 18.0))}</text>'
    )
    svg_parts.append(
        f'<text x="{pad_l + pw / 2.0:.1f}" y="{h - 10:.1f}" text-anchor="middle" font-size="11" font-weight="700" fill="{ed["text_secondary"]}">{_esc(_truncate_units(x_title, 22.0))} →</text>'
    )

    total_pts = sum(len(g["pts"]) for g in groups)
    dot_r = 6.5 if total_pts <= 20 else 4.8
    label_points = all(len(g["pts"]) <= 2 for g in groups) and len(groups) <= 10
    placed_labels: list[tuple[float, float]] = []

    for g in groups:
        col = g["color"]
        for xv, yv in g["pts"]:
            px, py = x_at(xv), y_at(yv)
            svg_parts.append(
                f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{dot_r:.1f}" fill="{col}" fill-opacity="0.86" stroke="{ed["ink"]}" stroke-width="1.2"/>'
            )
            if label_points:
                anchor = "end" if px > pad_l + pw * 0.78 else "start"
                lx = px - 9.0 if anchor == "end" else px + 9.0
                ly = py + 3.5
                for ox, oy in placed_labels:
                    if abs(lx - ox) < 60.0 and abs(ly - oy) < 13.0:
                        ly = oy - 14.0 if oy > pad_t + 26.0 else oy + 14.0
                ly = max(pad_t + 12.0, min(pad_t + ph - 6.0, ly))
                placed_labels.append((lx, ly))
                svg_parts.append(
                    f'<text x="{lx:.1f}" y="{ly:.1f}" text-anchor="{anchor}" font-size="10.5" font-weight="700" fill="{ed["text"]}">{_esc(_truncate_units(g["name"], 8.0))}</text>'
                )

    svg = f'<svg width="100%" viewBox="0 0 {w} {h}" xmlns="http://www.w3.org/2000/svg">{"".join(svg_parts)}</svg>'
    legend = _render_legend_html([(g["name"], g["color"]) for g in groups]) if len(groups) > 1 else ""
    return svg + legend


def _render_custom_stat_card(
    datasets: list[dict[str, Any]],
    series_defs: list[dict[str, Any]],
    ed: dict[str, Any],
) -> str:
    non_empty = [ds for ds in datasets if ds.get("rows")][:6]
    if not non_empty or not series_defs:
        return '<div class="ed-empty"><div class="ed-empty-title">暂无核心指标数据</div></div>'

    cols = 2 if len(series_defs) in {1, 2, 4} else 3
    sections = []
    for p_idx, ds in enumerate(non_empty):
        pname = str((ds.get("player") or {}).get("gameName") or f"玩家{p_idx + 1}")
        pcol = ed["chart_colors"][p_idx % len(ed["chart_colors"])]
        row = ds["rows"][0] if ds["rows"] else {}
        head = (
            f'<div class="ed-player-head"><span class="ed-player-dot" style="background:{pcol};"></span><span>{_esc(pname)}</span></div>'
            if len(non_empty) > 1
            else ""
        )
        tiles = []
        for s_idx, s in enumerate(series_defs):
            col = _harmonize_color(s.get("color"), ed, s_idx)
            val_str = _fmt_metric_val(row.get(s["field"]), field=s["field"], compact=False)
            tiles.append(
                '<div class="ed-kpi-tile">'
                f'<div class="ed-kpi-accent" style="background:{col};"></div>'
                '<div class="ed-kpi-body">'
                f'<div class="ed-kpi-label">{_esc(s["name"])}</div>'
                f'<div class="ed-kpi-val" style="color:{col};">{_esc(val_str)}</div>'
                "</div></div>"
            )
        sections.append(
            f'<div class="ed-stat-section">{head}<div class="ed-kpi-grid" style="grid-template-columns:repeat({cols}, minmax(0, 1fr));">{"".join(tiles)}</div></div>'
        )
    return "".join(sections)


def _render_custom_list(
    viz: dict[str, Any],
    query: dict[str, Any],
    datasets: list[dict[str, Any]],
    series_defs: list[dict[str, Any]],
    ed: dict[str, Any],
    zh_resolver: Callable[..., Any] | None,
) -> str:
    if not datasets or not series_defs:
        return '<div class="ed-empty"><div class="ed-empty-title">暂无排行数据</div></div>'

    s0 = series_defs[0]
    extra_series = series_defs[1:3]
    is_agg = str(viz.get("compareMode") or "").lower() == "aggregate" and len(datasets) > 1
    classic_pal = _palette("night" if ed["is_dark"] else "paper")

    if is_agg:
        ranked = []
        for idx, ds in enumerate(datasets):
            row = (ds.get("rows") or [{}])[0] if ds.get("rows") else {}
            ranked.append(
                {
                    "name": str((ds.get("player") or {}).get("gameName") or f"玩家{idx + 1}"),
                    "val": _safe_float(row.get(s0["field"]), 0.0),
                    "row": row,
                    "meta": {},
                }
            )
        ranked.sort(key=lambda x: x["val"], reverse=True)
        max_v = max([1e-6] + [abs(x["val"]) for x in ranked])
        bar_col = _harmonize_color(s0.get("color"), ed, 0)
        rows_html = []
        for idx, item in enumerate(ranked[:12], start=1):
            r_cls = f"ed-rank ed-rank-{idx}" if idx <= 3 else "ed-rank"
            pct = min(100.0, max(0.0, (abs(item["val"]) / max_v) * 100.0))
            extras = " · ".join(
                f"{es['name']} {_fmt_metric_val(item['row'].get(es['field']), field=es['field'], compact=True)}"
                for es in extra_series
            )
            extra_html = f'<div class="ed-mono" style="font-size:10px;color:{ed["muted"]};margin-top:2px;">{_esc(extras)}</div>' if extras else ""
            rows_html.append(
                '<div class="ed-list-row">'
                '<div style="display:flex;align-items:center;gap:10px;min-width:0;flex:1.4;">'
                f'<span class="{r_cls}">{idx:02d}</span>'
                '<div style="min-width:0;flex:1;">'
                f'<div style="font-weight:700;font-size:13px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">{_esc(item["name"])}</div>'
                f"{extra_html}"
                "</div></div>"
                '<div style="width:190px;flex-shrink:0;">'
                f'<div class="ed-bar-track"><div class="ed-bar-fill" style="width:{pct:.1f}%;background:{bar_col};"></div></div>'
                "</div>"
                f'<div class="ed-mono" style="width:110px;text-align:right;font-weight:800;font-size:13.5px;flex-shrink:0;color:{ed["text"]};">{_esc(_fmt_metric_val(item["val"], field=s0["field"], compact=False))}</div>'
                "</div>"
            )
        header_note = f'<div style="display:flex;justify-content:space-between;padding:0 10px 7px 10px;font-size:10.5px;font-weight:700;color:{ed["muted"]};border-bottom:1px solid {ed["ink"]};"><span>群友排名</span><span>{_esc(s0["name"])}</span></div>'
        return header_note + f'<div class="ed-list-rows">{"".join(rows_html)}</div>'

    # Overlay / per-player ranked list
    cat_field = str(viz.get("categoryField") or "").strip()
    if not cat_field:
        gb = query.get("groupBy")
        if isinstance(gb, list) and gb:
            cat_field = str(gb[0])

    non_empty = [ds for ds in datasets if ds.get("rows")][:4]
    if not non_empty:
        return '<div class="ed-empty"><div class="ed-empty-title">暂无排行数据</div></div>'

    sections = []
    for p_idx, ds in enumerate(non_empty):
        pname = str((ds.get("player") or {}).get("gameName") or f"玩家{p_idx + 1}")
        pcol = _harmonize_color(s0.get("color") if len(non_empty) == 1 else None, ed, p_idx)
        rows = list(ds["rows"])[:12]
        max_v = max([1e-6] + [abs(_safe_float(r.get(s0["field"]), 0.0)) for r in rows])
        head = (
            f'<div class="ed-player-head"><span class="ed-player-dot" style="background:{pcol};"></span><span>{_esc(pname)}</span></div>'
            if len(non_empty) > 1
            else f'<div style="display:flex;justify-content:space-between;padding:0 10px 7px 10px;font-size:10.5px;font-weight:700;color:{ed["muted"]};border-bottom:1px solid {ed["ink"]};"><span>排行项</span><span>{_esc(s0["name"])}</span></div>'
        )
        rows_html = []
        for idx, r in enumerate(rows, start=1):
            raw_cat = r.get(cat_field) if cat_field else idx
            disp_name, meta = _resolve_cat(cat_field, raw_cat, zh_resolver) if cat_field else (f"#{idx}", {})
            val = _safe_float(r.get(s0["field"]), 0.0)
            pct = min(100.0, max(0.0, (abs(val) / max_v) * 100.0))
            r_cls = f"ed-rank ed-rank-{idx}" if idx <= 3 else "ed-rank"

            # Optional champion role emblem or augment rarity styling
            icon_html = ""
            badge_html = ""
            row_style = ""
            row_bar_col = pcol
            if meta.get("kind") == "champion":
                icon_html = _svg_role_badge(str(meta.get("role") or "fighter"), classic_pal, size=24)
            elif meta.get("kind") == "augment":
                tier = int(meta.get("tier") or 0)
                tlabel = meta.get("tierLabel") or augment_tier_label_zh(tier)
                if tier == 3:
                    row_style = f' style="background:{ed["plum_soft"]};border-left-color:{ed["plum"]};"'
                    badge_html = f'<span class="ed-tier-badge" style="color:{ed["plum"]};">{_esc(tlabel or "棱彩")}</span>'
                    row_bar_col = ed["plum"]
                elif tier == 2:
                    row_style = f' style="background:{ed["ochre_soft"]};border-left-color:{ed["ochre"]};"'
                    badge_html = f'<span class="ed-tier-badge" style="color:{ed["ochre"]};">{_esc(tlabel or "黄金")}</span>'
                    row_bar_col = ed["ochre"]
                elif tier == 1 and tlabel:
                    badge_html = f'<span class="ed-tier-badge" style="color:{ed["muted"]};">{_esc(tlabel)}</span>'

            extras = " · ".join(
                f"{es['name']} {_fmt_metric_val(r.get(es['field']), field=es['field'], compact=True)}"
                for es in extra_series
            )
            extra_html = f'<div class="ed-mono" style="font-size:10px;color:{ed["muted"]};margin-top:2px;">{_esc(extras)}</div>' if extras else ""

            rows_html.append(
                f'<div class="ed-list-row"{row_style}>'
                '<div style="display:flex;align-items:center;gap:9px;min-width:0;flex:1.45;">'
                f'<span class="{r_cls}">{idx:02d}</span>'
                f"{icon_html}"
                '<div style="min-width:0;flex:1;">'
                '<div style="display:flex;align-items:center;gap:6px;min-width:0;">'
                f'<span style="font-weight:700;font-size:12.5px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">{_esc(disp_name)}</span>'
                f"{badge_html}"
                "</div>"
                f"{extra_html}"
                "</div></div>"
                '<div style="width:168px;flex-shrink:0;">'
                f'<div class="ed-bar-track"><div class="ed-bar-fill" style="width:{pct:.1f}%;background:{row_bar_col};"></div></div>'
                "</div>"
                f'<div class="ed-mono" style="width:104px;text-align:right;font-weight:800;font-size:13px;flex-shrink:0;color:{ed["text"]};">{_esc(_fmt_metric_val(val, field=s0["field"], compact=False))}</div>'
                "</div>"
            )
        sections.append(f'<div class="ed-stat-section">{head}<div class="ed-list-rows">{"".join(rows_html)}</div></div>')
    return "".join(sections)


def render_custom_plugin_html(
    plugin_config: dict[str, Any],
    datasets: list[dict[str, Any]],
    *,
    subtitle: str = "",
    theme: str = "light",
    zh_resolver: Callable[..., Any] | None = None,
) -> str:
    """Render any of the 7 Orianna custom plugin chart types into a crisp
    zero-CDN Refined Editorial Ligne Claire HTML + inline SVG card (light/dark).
    """
    ed = _editorial_palette(theme)
    cfg = plugin_config if isinstance(plugin_config, dict) else {}
    manifest = cfg.get("manifest") if isinstance(cfg.get("manifest"), dict) else {}
    query = cfg.get("dataQuery") if isinstance(cfg.get("dataQuery"), dict) else {}
    viz = cfg.get("visualization") if isinstance(cfg.get("visualization"), dict) else {}

    viz_type = str(viz.get("type") or "bar").strip().lower()
    if viz_type not in _VIZ_LABELS_ZH:
        viz_type = "bar"

    title = str(manifest.get("name") or "自定义数据图谱").strip()
    desc = str(manifest.get("description") or "").strip()
    ds_list = [d for d in (datasets or []) if isinstance(d, dict)]
    series_defs = _infer_series(viz, query)
    has_any_rows = any(bool(d.get("rows")) for d in ds_list)

    compare_mode = str(viz.get("compareMode") or "overlay").strip().lower()
    mode_tag = ""
    if len(ds_list) > 1:
        mode_tag = "多人聚合对比" if compare_mode == "aggregate" else "多序列叠加"

    player_names = [
        str((d.get("player") or {}).get("gameName") or "").strip()
        for d in ds_list
        if str((d.get("player") or {}).get("gameName") or "").strip()
    ]
    if subtitle:
        sub_left = subtitle
    elif player_names:
        shown_p = "、".join(player_names[:5])
        if len(player_names) > 5:
            shown_p += f" 等 {len(player_names)} 人"
        sub_left = f"采样召唤师：{shown_p}"
    else:
        sub_left = "本群授权战绩数据"

    total_rows = sum(len(d.get("rows") or []) for d in ds_list)
    sub_right = f"共 {len(ds_list)} 位召唤师 · {total_rows} 条记录"

    if not has_any_rows:
        stage_inner = (
            '<div class="ed-empty">'
            '<div class="ed-empty-title">暂无符合筛选条件的数据</div>'
            '<div class="ed-empty-desc">可以尝试放宽模式、英雄、分路条件或增加采样场次后重新生成图谱。</div>'
            "</div>"
        )
    elif viz_type == "line":
        stage_inner = _render_custom_line(viz, query, ds_list, series_defs, ed, zh_resolver)
    elif viz_type == "bar":
        stage_inner = _render_custom_bar(viz, query, ds_list, series_defs, ed, zh_resolver)
    elif viz_type == "radar":
        stage_inner = _render_custom_radar(viz, query, ds_list, series_defs, ed)
    elif viz_type == "pie":
        stage_inner = _render_custom_pie(viz, query, ds_list, series_defs, ed, zh_resolver)
    elif viz_type == "scatter":
        stage_inner = _render_custom_scatter(viz, query, ds_list, series_defs, ed)
    elif viz_type == "stat-card":
        stage_inner = _render_custom_stat_card(ds_list, series_defs, ed)
    else:  # list
        stage_inner = _render_custom_list(viz, query, ds_list, series_defs, ed, zh_resolver)

    mode_badge_html = f'<span class="ed-kicker">{_esc(mode_tag)}</span>' if mode_tag else ""
    desc_html = f'<div class="ed-desc">{_esc(desc)}</div>' if desc else ""
    stamp_text = f"{len(ds_list)} 人图谱" if len(ds_list) > 1 else _VIZ_LABELS_ZH[viz_type]

    body = (
        '<section class="ed-card">'
        '<div class="ed-header">'
        '<div class="ed-header-left">'
        f"{_svg_custom_crest(viz_type, ed)}"
        '<div class="ed-titles">'
        '<div class="ed-kicker-row">'
        '<span class="ed-kicker">ORIANNA · 自定义图谱</span>'
        f'<span class="ed-kicker ed-kicker-accent">{_esc(_VIZ_LABELS_ZH[viz_type])}</span>'
        f"{mode_badge_html}"
        "</div>"
        f'<div class="ed-title">{_esc(title)}</div>'
        f"{desc_html}"
        "</div></div>"
        f'<span class="ed-stamp">{_esc(stamp_text)}</span>'
        "</div>"
        '<div class="ed-sub-bar">'
        f'<span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">{_esc(sub_left)}</span>'
        f'<span class="ed-mono" style="flex-shrink:0;">{_esc(sub_right)}</span>'
        "</div>"
        "</section>"
        '<section class="ed-card">'
        f'<div class="ed-stage">{stage_inner}</div>'
        "</section>"
        '<footer class="ed-footer">'
        "<span>发条自定义图谱引擎 · 群内授权数据</span>"
        "<span>点击附带链接可打开网页交互图表或复制配置</span>"
        "</footer>"
    )

    width = 820
    return (
        '<!doctype html><html lang="zh-CN"><head><meta charset="utf-8">'
        f"<style>{_editorial_css(ed, width=width)}</style></head><body>"
        f'<main id="ori-card-root" class="ed-root">{body}</main>'
        "</body></html>"
    )


# ---------------------------------------------------------------------------
# Local Offline 2x Chromium Renderer (zero remote T2I leaks, bounded memory)
# ---------------------------------------------------------------------------

class CardRenderer:
    """Async HTML -> 2x PNG renderer using AstrBot's local offline Chromium runtime."""

    def __init__(self) -> None:
        self._lock: asyncio.Lock | None = None

    def _get_lock(self) -> asyncio.Lock:
        if self._lock is None:
            self._lock = asyncio.Lock()
        return self._lock

    async def render_png(
        self,
        html_doc: str,
        *,
        star: Any = None,
        timeout: float = 15.0,
        width: int = 840,
    ) -> bytes | None:
        eff_timeout = max(12.0, float(timeout or 15.0))
        try:
            return await asyncio.wait_for(
                self._render_local(html_doc, width=width),
                timeout=eff_timeout,
            )
        except Exception as exc:
            logger.warning("Orianna Ligne Claire card rendering failed: %s", exc)
            return None

    async def _render_local(self, html_doc: str, *, width: int = 840) -> bytes | None:
        if callable(_bot_render_html):
            return await _bot_render_html(
                html_doc,
                width=width,
                height=120,
                scale=2,
                selector="#ori-card-root",
            )

        from playwright.async_api import async_playwright

        executable = _CLASSIC_RUNTIME / "chromium" / "chrome-headless-shell"
        libs = str(_CLASSIC_RUNTIME / "lib")
        launch_kwargs: dict[str, Any] = {"headless": True, "timeout": 10000}
        if executable.is_file():
            launch_kwargs["executable_path"] = str(executable)
            launch_kwargs["env"] = {**os.environ, "LD_LIBRARY_PATH": libs}

        async with self._get_lock():
            async with async_playwright() as pw:
                browser = await pw.chromium.launch(**launch_kwargs)
                try:
                    page = await browser.new_page(
                        viewport={"width": width, "height": 120},
                        device_scale_factor=2,
                        offline=True,
                        java_script_enabled=False,
                        service_workers="block",
                    )
                    await page.set_content(html_doc, wait_until="load")
                    locator = page.locator("#ori-card-root")
                    if await locator.count() > 0:
                        return await locator.screenshot(type="png")
                    return await page.screenshot(type="png", full_page=True)
                finally:
                    await browser.close()

    async def aclose(self) -> None:
        return None
