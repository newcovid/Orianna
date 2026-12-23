"""Orianna v2.3 AstrBot plugin for 小乐机器人 (Ligne Claire cards, 7-type custom charts, enemy-context & group_shell bridge)."""
from __future__ import annotations

import asyncio
import base64
import json
import logging
import re
import time
import uuid
from collections import Counter
from datetime import datetime
from pathlib import Path
from typing import Any
from urllib.parse import quote
from zoneinfo import ZoneInfo

import aiohttp
from astrbot.api.event import AstrMessageEvent, MessageChain, filter
from astrbot.api.star import Context, Star, StarTools, register
from astrbot.core.star.star import star_map

try:
    from astrbot.api.message_components import Image as AstrImage
    from astrbot.api.message_components import Plain as AstrPlain
except ImportError:
    AstrImage = None
    AstrPlain = None

try:
    from astrbot.core.agent.tool import ToolSet as _AstrToolSet
    from astrbot.core.provider.entities import ProviderRequest as _AstrProviderRequest
except Exception:
    _AstrToolSet = None
    _AstrProviderRequest = Any  # type: ignore[misc,assignment]

try:
    from astrbot.core.agent.context.qq_policy import agent_scope as _agent_scope
except Exception:
    _agent_scope = None

try:
    from data.bot_services import member_names as _member_names
    from data.bot_services import plugin_bridge as _plugin_bridge
    from data.bot_services import runtime as _bot_runtime
    from data.bot_services.scope import GroupScope as _BotGroupScope
except Exception:
    _member_names = None
    _plugin_bridge = None
    _bot_runtime = None
    _BotGroupScope = None

from .card_renderer import (
    CardRenderer,
    render_compare_html,
    render_custom_plugin_html,
    render_live_status_html,
    render_match_review_html,
    render_recent_matches_html,
    render_synergy_html,
    render_weekly_digest_html,
    resolve_theme,
)
from .lol_zh_cn import (
    augment_zh,
    champion_info,
    champion_zh,
    enrich_dataset_row,
    fmt_duration_zh,
    fmt_elapsed_zh,
    fmt_num_zh,
    item_tags,
    item_zh,
    live_state_zh,
    localize_player_name,
    multikill_zh,
    perk_zh,
    position_zh,
    queue_zh,
    search_items_zh,
    spell_zh,
)
from .timeline_formatter import (
    format_laning_slice,
    format_objectives_slice,
    format_overview_slice,
    format_player_pacing_slice,
    format_turning_points_slice,
)

logger = logging.getLogger(__name__)

_SHANGHAI = ZoneInfo("Asia/Shanghai")
_PLATFORM_ID = getattr(_bot_runtime, "PLATFORM", "xiaole-qq-official")
_PENDING_TTL_SECS = 120.0
_MAX_CARDS_PER_TURN = 2
_GROUP_SHELL_SOCKET = "/AstrBot/data/shell-broker/runner.sock"
_GROUP_SHELL_MAX_BYTES = 7 * 1024 * 1024
_POSITION_FILTER_MAP: dict[str, str] = {
    "TOP": "TOP",
    "上单": "TOP",
    "上路": "TOP",
    "上": "TOP",
    "JUNGLE": "JUNGLE",
    "JG": "JUNGLE",
    "打野": "JUNGLE",
    "野": "JUNGLE",
    "MIDDLE": "MIDDLE",
    "MID": "MIDDLE",
    "中单": "MIDDLE",
    "中路": "MIDDLE",
    "中": "MIDDLE",
    "BOTTOM": "BOTTOM",
    "BOT": "BOTTOM",
    "ADC": "BOTTOM",
    "下路": "BOTTOM",
    "射手": "BOTTOM",
    "UTILITY": "UTILITY",
    "SUPPORT": "UTILITY",
    "SUP": "UTILITY",
    "辅助": "UTILITY",
    "辅": "UTILITY",
}
_HEX32_RE = re.compile(r"^[0-9A-Fa-f]{32}$")
_MENTION_TAG_RE = re.compile(
    r'<qqbot-at-user\s+id="(?P<qbid>[A-Za-z0-9_-]{24,80})"\s*/?>'
    r"|<@!?(?P<angleid>[A-Za-z0-9_-]{24,80})>"
)

_DEFAULT_GROUP_CFG: dict[str, Any] = {
    "enabled": True,
    "squad_broadcast": True,
    "weekly_digest": True,
    "min_squad_members": 2,
    "card_theme": "paper",
    "language": "zh-CN",
}

_SUBCMD_ALIASES: dict[str, str] = {
    "help": "help",
    "h": "help",
    "?": "help",
    "帮助": "help",
    "指令": "help",
    "bind": "bind",
    "绑定": "bind",
    "认领": "bind",
    "bindfor": "admin_bind",
    "adminbind": "admin_bind",
    "proxybind": "admin_bind",
    "代绑": "admin_bind",
    "帮绑": "admin_bind",
    "为他人绑定": "admin_bind",
    "unbindfor": "admin_unbind",
    "adminunbind": "admin_unbind",
    "代解绑": "admin_unbind",
    "帮解绑": "admin_unbind",
    "privacy": "privacy",
    "隐私": "privacy",
    "共享": "privacy",
    "recent": "recent",
    "r": "recent",
    "战绩": "recent",
    "近期": "recent",
    "match": "match",
    "review": "match",
    "复盘": "match",
    "对局": "match",
    "timeline": "timeline",
    "tl": "timeline",
    "时间线": "timeline",
    "节奏": "timeline",
    "synergy": "synergy",
    "syn": "synergy",
    "羁绊": "synergy",
    "开黑": "synergy",
    "compare": "compare",
    "cmp": "compare",
    "对比": "compare",
    "雷达": "compare",
    "live": "live",
    "实时": "live",
    "直播": "live",
    "在打": "live",
    "weekly": "weekly",
    "week": "weekly",
    "周报": "weekly",
    "members": "members",
    "list": "members",
    "成员": "members",
    "名单": "members",
}

_PRIVACY_ALIASES: dict[str, str] = {
    "on": "on",
    "open": "on",
    "enable": "on",
    "开启": "on",
    "开": "on",
    "off": "off",
    "close": "off",
    "disable": "off",
    "关闭": "off",
    "关": "off",
    "unbind": "unbind",
    "解绑": "unbind",
    "解除": "unbind",
}

_on_decorating_result = getattr(filter, "on_decorating_result", None) or (lambda **k: lambda f: f)
_after_message_sent = getattr(filter, "after_message_sent", None) or (lambda **k: lambda f: f)
_on_llm_request = getattr(filter, "on_llm_request", None) or (lambda **k: lambda f: f)

_ORIANNA_USER_TOOL_NAMES: tuple[str, ...] = (
    "lol_recent_matches",
    "lol_match_review",
    "lol_timeline_overview",
    "lol_timeline_laning",
    "lol_timeline_objectives",
    "lol_timeline_turning_points",
    "lol_timeline_player_pacing",
    "lol_squad_synergy",
    "lol_compare_players",
    "lol_metrics_schema",
    "lol_craft_plugin",
    "lol_query_dataset",
    "lol_match_context_dataset",
    "lol_live_status",
    "lol_bind_account",
    "lol_privacy_toggle",
)
_ORIANNA_ADMIN_TOOL_NAMES: tuple[str, ...] = (
    "lol_admin_bind_account",
    "lol_admin_unbind_account",
)
_ORIANNA_ALL_TOOL_NAMES: tuple[str, ...] = _ORIANNA_USER_TOOL_NAMES + _ORIANNA_ADMIN_TOOL_NAMES


class OriannaGroupGuard(filter.CustomFilter):
    """Restrict /lol command visibility and dispatch to configured QQ groups."""

    def __init__(self, raise_error: bool = False) -> None:
        super().__init__(raise_error)

    def _instance(self) -> OriannaPlugin | None:
        meta = star_map.get(__name__)
        inst = getattr(meta, "star_cls", None) if meta else None
        return inst if isinstance(inst, OriannaPlugin) else None

    def filter(self, event: AstrMessageEvent, cfg: Any) -> bool:
        inst = self._instance()
        return bool(inst is not None and inst._group_allowed(event))

    def menu_available(self, event: AstrMessageEvent) -> bool:
        inst = self._instance()
        if inst is None or not inst._group_allowed(event):
            return False
        gid = _get_group_id(event)
        if not gid:
            return False
        gcfg = inst._read_group_cfg(gid)
        return bool(gcfg.get("enabled", True))


class OriannaSuperuserGuard(filter.CustomFilter):
    """Restrict superuser-only LOL admin commands to configured groups and superusers."""

    def __init__(self, raise_error: bool = False) -> None:
        super().__init__(raise_error)

    def _instance(self) -> OriannaPlugin | None:
        meta = star_map.get(__name__)
        inst = getattr(meta, "star_cls", None) if meta else None
        return inst if isinstance(inst, OriannaPlugin) else None

    def filter(self, event: AstrMessageEvent, cfg: Any) -> bool:
        inst = self._instance()
        return bool(inst is not None and inst._group_allowed(event) and inst._is_superuser(event))

    def menu_available(self, event: AstrMessageEvent) -> bool:
        inst = self._instance()
        if inst is None or not inst._group_allowed(event) or not inst._is_superuser(event):
            return False
        gid = _get_group_id(event)
        if not gid:
            return False
        gcfg = inst._read_group_cfg(gid)
        return bool(gcfg.get("enabled", True))


def _event_key(event: Any) -> Any:
    msg_obj = getattr(event, "message_obj", None)
    msg_id = getattr(msg_obj, "message_id", None) if msg_obj is not None else None
    return msg_id if msg_id is not None else id(event)


def _parse_riot_id(raw: str) -> tuple[str, str | None]:
    text = (raw or "").strip()
    if "#" in text:
        name, tag = text.split("#", 1)
        return name.strip(), tag.strip() or None
    return text, None


def _get_group_id(event: AstrMessageEvent) -> str:
    gid = getattr(event, "get_group_id", lambda: "")()
    return str(gid or "").strip()


def _get_sender_id(event: AstrMessageEvent) -> str:
    sid = getattr(event, "get_sender_id", lambda: "")()
    return str(sid or "").strip()


def _cjk_space_variants(name: str) -> list[str]:
    """Generate spaced variants for short unspaced CJK Riot names (e.g. '救赎' -> '救 赎')."""
    s = (name or "").strip()
    if not s or " " in s or not (2 <= len(s) <= 4):
        return []
    if not all("\u4e00" <= ch <= "\u9fff" for ch in s):
        return []
    if len(s) == 2:
        return [f"{s[0]} {s[1]}"]
    if len(s) == 3:
        return [" ".join(s), f"{s[0]} {s[1:]}", f"{s[:2]} {s[2]}"]
    return [" ".join(s), f"{s[:2]} {s[2:]}"]


def _parse_admin_bind_arg(arg: str, mentioned: list[str]) -> tuple[str, str]:
    """Split admin-bind argument string into (target_member, riot_id), preserving Riot ID spaces."""
    text = (arg or "").strip()
    if not text:
        return (mentioned[0] if len(mentioned) == 1 else ""), ""
    if len(mentioned) == 1:
        first_tok, *rest = text.split(maxsplit=1)
        if _HEX32_RE.fullmatch(first_tok) and rest:
            return first_tok, rest[0].strip()
        if first_tok.startswith("@") and rest:
            return mentioned[0], rest[0].strip()
        return mentioned[0], text
    parts = text.split(maxsplit=1)
    if len(parts) < 2:
        return parts[0], ""
    return parts[0].strip(), parts[1].strip()


def _extract_mentions(event: AstrMessageEvent, raw_text: str) -> list[str]:
    """Extract mentioned non-bot QQ OpenIDs from command text (avoiding outer-message leak in orchestrated dispatch)."""
    self_id = str(getattr(event, "get_self_id", lambda: "")() or "").strip()
    is_orchestrated = bool(
        _plugin_bridge is not None and _plugin_bridge.get_dispatch_delivery_mode(event) is not None
    )
    mentioned: list[str] = []
    if not is_orchestrated and _bot_runtime is not None:
        try:
            mentioned = [
                u for u in (_bot_runtime.mentioned_members(event) or [])
                if u and u != self_id
            ]
        except Exception:
            mentioned = []

    for m in _MENTION_TAG_RE.finditer(raw_text or ""):
        uid = m.group("qbid") or m.group("angleid") or ""
        if uid and uid != self_id and uid not in mentioned:
            mentioned.append(uid)
    return mentioned


def _extract_command_args(event: AstrMessageEvent) -> tuple[str, str, list[str]]:
    """Extract (subcommand, arg_text, mentioned_openids) reliably across prefixes & mentions."""
    raw = str(getattr(event, "get_message_str", lambda: "")() or getattr(event, "message_str", "") or "")
    mentioned = _extract_mentions(event, raw)

    cleaned = _MENTION_TAG_RE.sub(" ", raw).strip()
    # Strip optional wake prefixes like '/', '小乐', '小乐 /'
    cleaned = re.sub(r"^(?:小乐\s*)?[/／]?", "", cleaned).strip()
    parts = cleaned.split()
    if parts and parts[0].lower() in {"lol", "英雄联盟"}:
        parts = parts[1:]

    if not parts:
        return "help", "", mentioned
    raw_sub = parts[0].lower()
    sub = _SUBCMD_ALIASES.get(raw_sub, raw_sub)
    arg = " ".join(parts[1:]).strip()
    return sub, arg, mentioned


def _fmt_played_at_bj(ts_val: Any) -> str:
    """Format epoch ms (or seconds) into readable Asia/Shanghai time 'YYYY-MM-DD HH:MM'."""
    try:
        raw = int(float(ts_val or 0))
    except (TypeError, ValueError):
        return ""
    if raw <= 0:
        return ""
    sec = raw / 1000.0 if raw > 10_000_000_000 else float(raw)
    try:
        return datetime.fromtimestamp(sec, tz=_SHANGHAI).strftime("%Y-%m-%d %H:%M")
    except (OverflowError, OSError, ValueError):
        return ""


def _localize_match_summary_item(m: dict[str, Any]) -> dict[str, Any]:
    cid = m.get("champion_id")
    cname = m.get("champion_name")
    cz, ctitle, _ = champion_info(cid, cname)
    k = int(round(float(m.get("kills", 0))))
    d = int(round(float(m.get("deaths", 0))))
    a = int(round(float(m.get("assists", 0))))
    played_at = _fmt_played_at_bj(m.get("game_creation"))
    item: dict[str, Any] = {
        "platformId": m.get("platform_id"),
        "gameId": m.get("game_id"),
        "champion": cz,
        "championTitle": ctitle,
        "queueId": m.get("queue_id"),
        "queueName": queue_zh(m.get("queue_id"), m.get("game_mode")),
        "win": bool(m.get("win")),
        "result": "胜利" if m.get("win") else "落败",
        "kda": f"{k}/{d}/{a}",
        "kdaRatio": round(float(m.get("calc_kda") or m.get("kda") or ((k + a) / max(1, d))), 2),
        "damage": int(round(float(m.get("total_damage_dealt_to_champions", 0)))),
        "damageText": fmt_num_zh(m.get("total_damage_dealt_to_champions", 0)),
        "durationSec": int(round(float(m.get("game_duration", 0)))),
        "durationText": fmt_duration_zh(m.get("game_duration", 0)),
    }
    if played_at:
        item["playedAt"] = played_at
    if m.get("game_creation"):
        item["gameCreation"] = m.get("game_creation")
    pos = position_zh(m.get("individual_position") or m.get("position"))
    if pos:
        item["position"] = pos
    mk = multikill_zh(m)
    if mk:
        item["multiKill"] = mk
    if "hasTimeline" in m:
        item["hasTimeline"] = bool(m.get("hasTimeline"))
    return item


def _format_runes_compact(p: dict[str, Any]) -> str:
    keystone = perk_zh(p.get("perk0"))
    primary = perk_zh(p.get("perk_primary_style"))
    sub = perk_zh(p.get("perk_sub_style"))
    tree = "/".join(x for x in (primary, sub) if x)
    if keystone and tree:
        return f"{keystone}({tree})"
    return keystone or tree


def _format_team_summary(team: dict[str, Any]) -> dict[str, Any]:
    tid = int(team.get("team_id") or 0)
    bans: list[str] = []
    for b in team.get("bans") or []:
        if not isinstance(b, dict):
            continue
        bcid = int(b.get("champion_id") or 0)
        if bcid > 0:
            bans.append(champion_zh(bcid))

    obj_map = [
        ("tower", "塔"),
        ("dragon", "小龙"),
        ("baron", "大龙"),
        ("rift_herald", "先锋"),
        ("horde", "巢虫"),
        ("inhibitor", "水晶"),
    ]
    objectives: dict[str, int] = {}
    for key, zh_lbl in obj_map:
        raw_obj = team.get(key)
        if isinstance(raw_obj, dict):
            cnt = int(raw_obj.get("kills") or 0)
            if cnt > 0:
                objectives[zh_lbl] = cnt

    out: dict[str, Any] = {
        "team": "蓝色方" if tid == 100 else ("红色方" if tid == 200 else f"队伍{tid}"),
        "win": bool(team.get("win")),
    }
    if objectives:
        out["objectives"] = objectives
    if bans:
        out["bans"] = bans
    return out


def _localize_match_review_for_llm(data: dict[str, Any]) -> dict[str, Any]:
    detail = data.get("detail") or {}
    info = dict(detail.get("match_info") or {})
    info["queueName"] = queue_zh(info.get("queue_id"), info.get("game_mode"))
    info["durationText"] = fmt_duration_zh(info.get("game_duration", 0))

    participants_by_puuid: dict[str, dict[str, Any]] = {}
    for p in detail.get("participants") or []:
        if isinstance(p, dict) and p.get("puuid"):
            participants_by_puuid[str(p["puuid"])] = p

    localized_members = []
    for m in data.get("groupMembers") or []:
        cz, ctitle, _ = champion_info(m.get("championId"), m.get("championName"))
        row = dict(m)
        row["championName"] = cz
        row["championTitle"] = ctitle
        row["result"] = "胜利" if m.get("win") else "落败"
        row["damageText"] = fmt_num_zh(m.get("damage", 0))
        p_rec = participants_by_puuid.get(str(m.get("puuid") or ""))
        if p_rec:
            minor_runes = [
                perk_zh(p_rec.get(f"perk{i}"))
                for i in range(1, 6)
                if int(p_rec.get(f"perk{i}") or 0) > 0
            ]
            minor_runes = [r for r in minor_runes if r]
            if minor_runes:
                row["minorRunes"] = minor_runes
        localized_members.append(row)

    compact_participants = []
    for p in detail.get("participants") or []:
        cid = p.get("champion_id")
        cname = p.get("champion_name")
        cz, ctitle, _ = champion_info(cid, cname)
        raw_pname = p.get("riot_id_game_name") or p.get("summoner_name") or ""
        k = int(round(float(p.get("kills", 0))))
        d = int(round(float(p.get("deaths", 0))))
        a = int(round(float(p.get("assists", 0))))
        cs_total = int(round(float(p.get("total_minions_killed", 0)))) + int(
            round(float(p.get("neutral_minions_killed", 0)))
        )
        dmg_taken = int(round(float(p.get("total_damage_taken", 0))))
        items = [
            item_zh(p.get(f"item{slot}"))
            for slot in range(7)
            if int(p.get(f"item{slot}") or 0) > 0
        ]
        spells = [
            spell_zh(p.get(sk))
            for sk in ("spell1_id", "spell2_id")
            if int(p.get(sk) or 0) > 0
        ]
        augments = [
            augment_zh(p.get(f"player_augment_{i}"))
            for i in range(1, 7)
            if int(p.get(f"player_augment_{i}") or 0) > 0
        ]

        p_obj: dict[str, Any] = {
            "team": "蓝色方" if int(p.get("team_id", 0)) == 100 else "红色方",
            "win": bool(p.get("win")),
            "player": localize_player_name(raw_pname, cid, cname),
            "champion": cz,
            "championTitle": ctitle,
            "kda": f"{k}/{d}/{a}",
            "damage": int(round(float(p.get("total_damage_dealt_to_champions", 0)))),
            "damageText": fmt_num_zh(p.get("total_damage_dealt_to_champions", 0)),
            "gold": int(round(float(p.get("gold_earned", 0)))),
            "vision": int(round(float(p.get("vision_score", 0)))),
        }
        pos = position_zh(p.get("position") or p.get("individual_position"))
        if pos:
            p_obj["position"] = pos
        lvl = int(round(float(p.get("champ_level", 0))))
        if lvl > 0:
            p_obj["level"] = lvl
        if cs_total > 0:
            p_obj["cs"] = cs_total
        if dmg_taken > 0:
            p_obj["damageTaken"] = fmt_num_zh(dmg_taken)
        if spells:
            p_obj["spells"] = spells
        runes_str = _format_runes_compact(p)
        if runes_str:
            p_obj["runes"] = runes_str
        if items:
            p_obj["items"] = items
        if augments:
            p_obj["augments"] = augments
        compact_participants.append(p_obj)

    teams_compact = [
        _format_team_summary(t)
        for t in (info.get("teams") or [])
        if isinstance(t, dict)
    ]

    timeline_overview = None
    raw_overview = data.get("timelineOverview")
    if isinstance(raw_overview, dict) and raw_overview:
        timeline_overview = format_overview_slice(raw_overview)
    else:
        tl = detail.get("timeline") or {}
        frames = tl.get("frames") or []
        if frames:
            diffs = [(f.get("minute"), f.get("gold_diff_blue")) for f in frames]
            timeline_overview = {
                "minutes": len(frames),
                "maxBlueLead": max(diffs, key=lambda x: x[1]),
                "maxRedLead": min(diffs, key=lambda x: x[1]),
                "keyEventsCount": len(tl.get("key_events") or []),
            }

    played_at = _fmt_played_at_bj(info.get("game_creation"))
    out: dict[str, Any] = {
        "matchInfo": {
            "platformId": info.get("platform_id"),
            "gameId": info.get("game_id"),
            "queueId": info.get("queue_id"),
            "queueName": info["queueName"],
            "durationSec": info.get("game_duration"),
            "durationText": info["durationText"],
            "playedAt": played_at,
            "gameCreation": info.get("game_creation"),
        },
        "groupMembers": localized_members,
        "participants": compact_participants,
        "hasTimeline": timeline_overview is not None,
        "timelineOverview": timeline_overview,
        "shareUrl": data.get("shareUrl"),
    }
    if teams_compact:
        out["teams"] = teams_compact
    return out


def _build_global_filters(
    queue_id: int = 0,
    position: str = "",
    champion_id: int = 0,
) -> tuple[dict[str, Any] | None, list[str]]:
    """Build camelCase GlobalFilters payload and human-readable zh-CN filter tags."""
    gf: dict[str, Any] = {}
    tags: list[str] = []

    try:
        qid = int(float(queue_id or 0))
    except (TypeError, ValueError):
        qid = 0
    if qid > 0:
        gf["queueId"] = [qid]
        tags.append(queue_zh(queue_id=qid))

    pos_raw = str(position or "").strip()
    if pos_raw:
        norm_positions: list[str] = []
        for tok in re.split(r"[,，、/\s]+", pos_raw):
            t = tok.strip()
            if not t:
                continue
            mapped = _POSITION_FILTER_MAP.get(t) or _POSITION_FILTER_MAP.get(t.upper())
            if mapped and mapped not in norm_positions:
                norm_positions.append(mapped)
        if norm_positions:
            gf["position"] = norm_positions
            tags.append("/".join(position_zh(p) or p for p in norm_positions))

    try:
        cid = int(float(champion_id or 0))
    except (TypeError, ValueError):
        cid = 0
    if cid > 0:
        gf["championId"] = [cid]
        tags.append(champion_zh(champion_id=cid))

    return (gf or None), tags


def _percentile_int(sorted_vals: list[int], pct: float) -> int:
    if not sorted_vals:
        return 0
    if len(sorted_vals) == 1:
        return int(sorted_vals[0])
    pos = max(0.0, min(1.0, pct)) * (len(sorted_vals) - 1)
    lo = int(pos)
    hi = min(len(sorted_vals) - 1, lo + 1)
    frac = pos - lo
    return int(round(sorted_vals[lo] * (1.0 - frac) + sorted_vals[hi] * frac))


def _enrich_team_stats_zh(ts: dict[str, Any] | None) -> dict[str, Any] | None:
    if not isinstance(ts, dict):
        return None
    out = dict(ts)
    champs_zh: list[str] = []
    for c in ts.get("champions") or []:
        if isinstance(c, dict):
            champs_zh.append(champion_zh(c.get("championId"), c.get("championName")))
    out["championsZh"] = champs_zh
    if ts.get("maxHealChampionId") or ts.get("maxHealChampionName"):
        out["maxHealChampionZh"] = champion_zh(
            ts.get("maxHealChampionId"), ts.get("maxHealChampionName")
        )
    if ts.get("maxShieldChampionId") or ts.get("maxShieldChampionName"):
        out["maxShieldChampionZh"] = champion_zh(
            ts.get("maxShieldChampionId"), ts.get("maxShieldChampionName")
        )
    return out


def _localize_and_summarize_matches_context(
    raw_matches: list[dict[str, Any]],
) -> tuple[list[dict[str, Any]], list[dict[str, Any]], dict[str, Any]]:
    """Localize Hub `matches-context` records to zh-CN and compute anti-heal / anti-shield summary."""
    enriched_matches: list[dict[str, Any]] = []
    flat_member_rows: list[dict[str, Any]] = []
    match_enemy_heals: list[int] = []
    match_enemy_eff_hs: list[int] = []
    match_enemy_ally_shields: list[int] = []
    queue_counter: Counter[str] = Counter()

    for m in raw_matches:
        if not isinstance(m, dict):
            continue
        qid = m.get("queueId")
        gmode = m.get("gameMode")
        q_zh = queue_zh(qid, gmode)
        queue_counter[q_zh] += 1
        played_at = _fmt_played_at_bj(m.get("gameCreation"))
        dur_sec = int(m.get("gameDuration") or 0)
        has_enemy_ctx = bool(m.get("hasFullEnemyContext"))

        raw_team_stats = m.get("teamStats") or {}
        loc_team_stats: dict[str, Any] = {}
        for tid_k, ts in raw_team_stats.items():
            loc_ts = _enrich_team_stats_zh(ts)
            if loc_ts is not None:
                loc_team_stats[str(tid_k)] = loc_ts

        loc_members: list[dict[str, Any]] = []
        recorded_enemy_teams: set[int] = set()
        for gm in m.get("groupMembers") or []:
            if not isinstance(gm, dict):
                continue
            cid = gm.get("championId")
            cname = gm.get("championName")
            cz = champion_zh(cid, cname)
            items = [int(x) for x in (gm.get("items") or []) if int(x or 0) > 0]
            ah_items = [int(x) for x in (gm.get("antiHealItems") or []) if int(x or 0) > 0]
            ahc_items = [int(x) for x in (gm.get("antiHealCompletedItems") or []) if int(x or 0) > 0]
            as_items = [int(x) for x in (gm.get("antiShieldItems") or []) if int(x or 0) > 0]
            augs = [int(x) for x in (gm.get("augments") or []) if int(x or 0) > 0]

            ets = _enrich_team_stats_zh(gm.get("enemyTeamStats"))
            if has_enemy_ctx and isinstance(ets, dict):
                etid = int(ets.get("teamId") or 0)
                if etid not in recorded_enemy_teams:
                    recorded_enemy_teams.add(etid)
                    match_enemy_heals.append(int(ets.get("totalHeal") or 0))
                    match_enemy_eff_hs.append(int(ets.get("effectiveHealAndShielding") or 0))
                    match_enemy_ally_shields.append(int(ets.get("shieldingOnTeammates") or 0))

            gm_out = dict(gm)
            gm_out["championZh"] = cz
            gm_out["positionZh"] = position_zh(gm.get("position"))
            gm_out["itemsZh"] = [item_zh(i) for i in items]
            gm_out["antiHealItemsZh"] = [item_zh(i) for i in ah_items]
            gm_out["antiHealCompletedItemsZh"] = [item_zh(i) for i in ahc_items]
            gm_out["antiShieldItemsZh"] = [item_zh(i) for i in as_items]
            gm_out["augmentsZh"] = [augment_zh(a) for a in augs]
            gm_out["enemyTeamStats"] = ets
            loc_members.append(gm_out)

            et = ets if isinstance(ets, dict) else {}
            flat_member_rows.append(
                {
                    "platform_id": m.get("platformId"),
                    "game_id": m.get("gameId"),
                    "queue_id": qid,
                    "queue_zh": q_zh,
                    "game_creation": m.get("gameCreation"),
                    "played_at": played_at,
                    "game_duration": dur_sec,
                    "has_full_enemy_context": has_enemy_ctx,
                    "player_name": gm.get("gameName") or "群友",
                    "puuid": gm.get("puuid") or "",
                    "team_id": gm.get("teamId"),
                    "champion_id": cid,
                    "champion_zh": cz,
                    "win": bool(gm.get("win")),
                    "kills": int(gm.get("kills") or 0),
                    "deaths": int(gm.get("deaths") or 0),
                    "assists": int(gm.get("assists") or 0),
                    "damage": int(gm.get("damage") or 0),
                    "items": items,
                    "items_zh": gm_out["itemsZh"],
                    "anti_heal_items": ah_items,
                    "anti_heal_items_zh": gm_out["antiHealItemsZh"],
                    "anti_heal_completed_items": ahc_items,
                    "anti_shield_items": as_items,
                    "anti_shield_items_zh": gm_out["antiShieldItemsZh"],
                    "has_anti_heal": bool(gm.get("hasAntiHeal")),
                    "has_anti_heal_completed": bool(gm.get("hasAntiHealCompleted")),
                    "has_anti_shield": bool(gm.get("hasAntiShield")),
                    "has_anti_heal_or_shield": bool(gm.get("hasAntiHealOrShield")),
                    "enemy_total_heal": int(et.get("totalHeal") or 0),
                    "enemy_heal_per_minute": float(et.get("healPerMinute") or 0.0),
                    "enemy_heals_on_teammates": int(et.get("healsOnTeammates") or 0),
                    "enemy_shielding_on_teammates": int(et.get("shieldingOnTeammates") or 0),
                    "enemy_effective_heal_and_shielding": int(et.get("effectiveHealAndShielding") or 0),
                    "enemy_effective_heal_and_shielding_per_minute": float(
                        et.get("effectiveHealAndShieldingPerMinute") or 0.0
                    ),
                    "enemy_damage_self_mitigated": int(et.get("damageSelfMitigated") or 0),
                    "enemy_max_heal": int(et.get("maxHeal") or 0),
                    "enemy_max_effective_heal_and_shielding": int(
                        et.get("maxEffectiveHealAndShielding") or 0
                    ),
                    "enemy_top_healer_zh": et.get("maxHealChampionZh") or "",
                    "enemy_top_shielder_zh": et.get("maxShieldChampionZh") or "",
                    "enemy_champions_zh": et.get("championsZh") or [],
                }
            )

        loc_parts: list[dict[str, Any]] | None = None
        if isinstance(m.get("participants"), list):
            loc_parts = []
            for p in m["participants"]:
                if not isinstance(p, dict):
                    continue
                p_items = [int(x) for x in (p.get("items") or []) if int(x or 0) > 0]
                p_augs = [int(x) for x in (p.get("augments") or []) if int(x or 0) > 0]
                p_out = dict(p)
                p_out["player"] = localize_player_name(
                    p.get("player"), p.get("championId"), p.get("championName")
                )
                p_out["championZh"] = champion_zh(p.get("championId"), p.get("championName"))
                p_out["itemsZh"] = [item_zh(i) for i in p_items]
                p_out["augmentsZh"] = [augment_zh(a) for a in p_augs]
                loc_parts.append(p_out)

        m_out: dict[str, Any] = {
            "platformId": m.get("platformId"),
            "gameId": m.get("gameId"),
            "queueId": qid,
            "queueName": q_zh,
            "gameMode": gmode,
            "gameCreation": m.get("gameCreation"),
            "playedAt": played_at,
            "gameDuration": dur_sec,
            "durationText": fmt_duration_zh(dur_sec),
            "participantCount": int(m.get("participantCount") or 0),
            "hasFullEnemyContext": has_enemy_ctx,
            "teamStats": loc_team_stats,
            "groupMembers": loc_members,
        }
        if loc_parts is not None:
            m_out["participants"] = loc_parts
        enriched_matches.append(m_out)

    sorted_heals = sorted(match_enemy_heals)
    sorted_eff_hs = sorted(match_enemy_eff_hs)
    sorted_ally_shields = sorted(match_enemy_ally_shields)

    # Adaptive top-quartile (p75) thresholds with sane floors so small samples remain meaningful.
    high_heal_thr = max(50000, _percentile_int(sorted_heals, 0.75)) if sorted_heals else 60000
    high_eff_hs_thr = max(6000, _percentile_int(sorted_eff_hs, 0.75)) if sorted_eff_hs else 8000
    high_ally_shield_thr = (
        max(3000, _percentile_int(sorted_ally_shields, 0.75)) if sorted_ally_shields else 4000
    )

    by_player: dict[str, dict[str, Any]] = {}
    for row in flat_member_rows:
        pname = str(row["player_name"])
        st = by_player.setdefault(
            pname,
            {
                "player": pname,
                "games": 0,
                "fullRosterGames": 0,
                "wins": 0,
                "antiHealGames": 0,
                "antiHealCompletedGames": 0,
                "antiShieldGames": 0,
                "eitherGames": 0,
                "highEnemyHealGames": 0,
                "highEnemyHealAntiHealGames": 0,
                "highEnemyShieldGames": 0,
                "highEnemyShieldAntiShieldGames": 0,
                "highEnemyHealOrShieldGames": 0,
                "highEnemyHealOrShieldCounterGames": 0,
                "itemCounter": Counter(),
            },
        )
        st["games"] += 1
        if row["win"]:
            st["wins"] += 1
        if row["has_anti_heal"]:
            st["antiHealGames"] += 1
        if row["has_anti_heal_completed"]:
            st["antiHealCompletedGames"] += 1
        if row["has_anti_shield"]:
            st["antiShieldGames"] += 1
        if row["has_anti_heal_or_shield"]:
            st["eitherGames"] += 1

        for it_name in row["anti_heal_items_zh"] + row["anti_shield_items_zh"]:
            st["itemCounter"][it_name] += 1

        if row["has_full_enemy_context"]:
            st["fullRosterGames"] += 1
            is_hi_heal = (
                row["enemy_total_heal"] >= high_heal_thr
                or row["enemy_max_heal"] >= 25000
            )
            is_hi_shield = (
                row["enemy_effective_heal_and_shielding"] >= high_eff_hs_thr
                or row["enemy_shielding_on_teammates"] >= high_ally_shield_thr
            )
            if is_hi_heal:
                st["highEnemyHealGames"] += 1
                if row["has_anti_heal"]:
                    st["highEnemyHealAntiHealGames"] += 1
            if is_hi_shield:
                st["highEnemyShieldGames"] += 1
                if row["has_anti_shield"]:
                    st["highEnemyShieldAntiShieldGames"] += 1
            if is_hi_heal or is_hi_shield:
                st["highEnemyHealOrShieldGames"] += 1
                if (is_hi_heal and row["has_anti_heal"]) or (is_hi_shield and row["has_anti_shield"]):
                    st["highEnemyHealOrShieldCounterGames"] += 1

    def _pct(num: int, den: int) -> float:
        return round((num / den) * 100.0, 1) if den > 0 else 0.0

    leaderboard: list[dict[str, Any]] = []
    for st in by_player.values():
        g = st["games"]
        hh = st["highEnemyHealGames"]
        hs = st["highEnemyShieldGames"]
        hb = st["highEnemyHealOrShieldGames"]
        item_cnt: Counter[str] = st["itemCounter"]
        leaderboard.append(
            {
                "player": st["player"],
                "games": g,
                "fullRosterGames": st["fullRosterGames"],
                "wins": st["wins"],
                "winRatePct": _pct(st["wins"], g),
                "antiHealGames": st["antiHealGames"],
                "antiHealRatePct": _pct(st["antiHealGames"], g),
                "antiHealCompletedGames": st["antiHealCompletedGames"],
                "antiHealCompletedRatePct": _pct(st["antiHealCompletedGames"], g),
                "antiShieldGames": st["antiShieldGames"],
                "antiShieldRatePct": _pct(st["antiShieldGames"], g),
                "eitherGames": st["eitherGames"],
                "eitherRatePct": _pct(st["eitherGames"], g),
                "highEnemyHealGames": hh,
                "highEnemyHealAntiHealGames": st["highEnemyHealAntiHealGames"],
                "highEnemyHealAntiHealRatePct": _pct(st["highEnemyHealAntiHealGames"], hh),
                "highEnemyShieldGames": hs,
                "highEnemyShieldAntiShieldGames": st["highEnemyShieldAntiShieldGames"],
                "highEnemyShieldAntiShieldRatePct": _pct(st["highEnemyShieldAntiShieldGames"], hs),
                "highEnemyHealOrShieldGames": hb,
                "highEnemyHealOrShieldCounterGames": st["highEnemyHealOrShieldCounterGames"],
                "highEnemyHealOrShieldCounterRatePct": _pct(
                    st["highEnemyHealOrShieldCounterGames"], hb
                ),
                "counterItemBreakdown": dict(item_cnt.most_common(8)),
            }
        )

    leaderboard.sort(
        key=lambda x: (
            x["highEnemyHealOrShieldCounterRatePct"],
            x["eitherRatePct"],
            x["eitherGames"],
        ),
        reverse=True,
    )

    summary = {
        "queues": dict(queue_counter.most_common()),
        "enemyHealDistribution": {
            "sampleMatches": len(sorted_heals),
            "p25": _percentile_int(sorted_heals, 0.25),
            "p50": _percentile_int(sorted_heals, 0.50),
            "p75": _percentile_int(sorted_heals, 0.75),
            "p90": _percentile_int(sorted_heals, 0.90),
            "max": sorted_heals[-1] if sorted_heals else 0,
        },
        "enemyEffectiveHealShieldDistribution": {
            "sampleMatches": len(sorted_eff_hs),
            "p25": _percentile_int(sorted_eff_hs, 0.25),
            "p50": _percentile_int(sorted_eff_hs, 0.50),
            "p75": _percentile_int(sorted_eff_hs, 0.75),
            "p90": _percentile_int(sorted_eff_hs, 0.90),
            "max": sorted_eff_hs[-1] if sorted_eff_hs else 0,
        },
        "thresholdsUsed": {
            "highEnemyHeal": f"敌方总治疗 >= {high_heal_thr:,}（本样本 P75 与 50,000 取较大值）或敌方单英雄治疗 >= 25,000",
            "highEnemyShield": f"敌方有效治疗护盾 >= {high_eff_hs_thr:,}（本样本 P75 与 6,000 取较大值）或敌方队友护盾 >= {high_ally_shield_thr:,}",
        },
        "antiHealShieldLeaderboard": leaderboard,
    }
    return enriched_matches, flat_member_rows, summary


@register(
    "orianna",
    "Orianna contributors",
    "连接自托管 Orianna Hub，提供 QQ 群英雄联盟战绩档案、十人复盘、开黑羁绊、战力雷达、敌我上下文统计、7 类自定义清线图谱与 group_shell 数据桥接（Ligne Claire 风格，默认中文）",
    "2.3.0",
    "https://github.com/newcovid/Orianna",
)
class OriannaPlugin(Star):
    def __init__(self, context: Context, config: dict[str, Any] | None = None):
        super().__init__(context)
        self.config: dict[str, Any] = config or {}
        self.hub_url = str(self.config.get("hub_url") or "http://orianna-hub:3850").rstrip("/")
        self.bot_token = str(self.config.get("bot_token") or "").strip()
        self.public_base_url = str(
            self.config.get("public_base_url") or "https://orianna.mchaut.top"
        ).rstrip("/")
        self.poll_interval = max(10, int(self.config.get("poll_interval_seconds") or 30))
        self.weekly_hour = max(0, min(23, int(self.config.get("weekly_digest_hour") or 22)))
        self.card_timeout = max(12.0, float(self.config.get("card_render_timeout") or 15.0))

        self.scope = _BotGroupScope(context, self.config, "orianna") if _BotGroupScope else None
        self.data_dir = Path(StarTools.get_data_dir("orianna"))
        self.data_dir.mkdir(parents=True, exist_ok=True)

        self.renderer = CardRenderer()
        self._http: aiohttp.ClientSession | None = None
        self._pending_cards: dict[Any, tuple[float, list[bytes]]] = {}
        self._bg_tasks: list[asyncio.Task] = []
        self._bg_started = False

    async def initialize(self) -> None:
        self._ensure_bg_tasks()

    def _ensure_bg_tasks(self) -> None:
        if self._bg_started or not self.bot_token:
            return
        try:
            loop = asyncio.get_running_loop()
        except RuntimeError:
            return
        self._bg_started = True
        self._bg_tasks.append(loop.create_task(self._squad_broadcast_loop(), name="orianna-squad-broadcast"))
        self._bg_tasks.append(loop.create_task(self._weekly_digest_loop(), name="orianna-weekly-digest"))

    # ------------------------------------------------------------------
    # Group scoping & per-group config (`orianna_groups.json`)
    # ------------------------------------------------------------------

    def _allowed_groups_list(self) -> list[str]:
        if self.scope is not None:
            return list(getattr(self.scope, "groups", []) or [])
        groups: list[str] = []
        raw = str(self.config.get("official_group_openid") or "").strip()
        for g in raw.split(","):
            if g.strip() and g.strip() not in groups:
                groups.append(g.strip())
        extra = self.config.get("official_group_openids") or []
        if isinstance(extra, list):
            for g in extra:
                gs = str(g or "").strip()
                if gs and gs not in groups:
                    groups.append(gs)
        return groups

    def _group_allowed(self, event: AstrMessageEvent) -> bool:
        if self.scope is not None:
            return bool(self.scope.allowed(event))
        allowed = self._allowed_groups_list()
        if not allowed:
            return bool(_get_group_id(event))
        return _get_group_id(event) in allowed

    def _is_superuser(self, event: AstrMessageEvent) -> bool:
        if self.scope is not None:
            try:
                return bool(self.scope.superuser(event))
            except Exception:
                pass
        sender = _get_sender_id(event)
        if not sender:
            return False
        try:
            if event.is_admin():
                return True
        except Exception:
            pass
        try:
            cfg = self.context.get_config(umo=event.unified_msg_origin)
            if sender in [str(x) for x in cfg.get("admins_id", [])]:
                return True
        except Exception:
            pass
        try:
            gov_path = self.data_dir.parent.parent / "config" / "qq_group_governance_config.json"
            if gov_path.is_file():
                gov_cfg = json.loads(gov_path.read_text(encoding="utf-8-sig"))
                if sender in [str(x) for x in (gov_cfg.get("official_admin_openids") or [])]:
                    return True
        except Exception:
            pass
        return False

    def _known_group_members(self, group_id: str, event: Any = None) -> list[dict[str, str]]:
        """Collect known (openid, display_name, aliases) in this group, excluding the bot itself."""
        self_id = str(getattr(event, "get_self_id", lambda: "")() or "").strip() if event is not None else ""
        candidates: dict[str, dict[str, Any]] = {}

        def _register(uid: str, name: str, *, is_alias: bool = False) -> None:
            uid_s = str(uid or "").strip()
            if not uid_s or uid_s == self_id or not _HEX32_RE.fullmatch(uid_s):
                return
            entry = candidates.setdefault(uid_s, {"openid": uid_s, "name": "", "names": []})
            clean_n = str(name or "").strip()
            if clean_n and clean_n != "群友":
                if is_alias or not entry["name"]:
                    entry["name"] = clean_n
                if clean_n not in entry["names"]:
                    entry["names"].append(clean_n)

        if _member_names is not None:
            try:
                state = _member_names._load_state()
                obs = (state.get("observed") or {}).get(group_id) or {}
                for uid, uname in obs.items():
                    _register(uid, uname, is_alias=False)
                aliases = state.get("aliases") or {}
                for scope_key in ("*", group_id):
                    amap = aliases.get(scope_key)
                    if isinstance(amap, dict):
                        for uid, uname in amap.items():
                            _register(uid, uname, is_alias=True)
                if event is not None:
                    for uid, uname in _member_names._event_mention_map(event).items():
                        _register(uid, uname, is_alias=False)
            except Exception as exc:
                logger.debug("读取已知群成员缓存失败: %s", exc)

        out = [
            {
                "openid": item["openid"],
                "name": item["name"] or item["openid"][:8],
                "names": item["names"],
            }
            for item in candidates.values()
        ]
        out.sort(key=lambda x: x["name"])
        return out

    def _resolve_group_member_for_admin(
        self,
        event: AstrMessageEvent,
        group_id: str,
        target_member: str = "",
        mentioned: list[str] | None = None,
    ) -> tuple[str | None, str, str | None, list[dict[str, str]]]:
        """Resolve a target QQ group member for superuser proxy actions.

        Returns (qq_openid, display_name, error_message, known_members).
        """
        known = self._known_group_members(group_id, event=event)
        known_brief = [{"name": m["name"], "openid": m["openid"]} for m in known]
        self_id = str(getattr(event, "get_self_id", lambda: "")() or "").strip()

        ev_mentions: list[str] = list(mentioned or [])
        if not ev_mentions and _bot_runtime is not None:
            try:
                ev_mentions = [u for u in (_bot_runtime.mentioned_members(event) or []) if u != self_id]
            except Exception:
                ev_mentions = []

        raw = str(target_member or "").strip()
        # Check explicit mention markup inside target_member
        tag_m = _MENTION_TAG_RE.search(raw)
        if tag_m:
            uid = (tag_m.group("qbid") or tag_m.group("angleid") or "").strip()
            if uid and uid != self_id:
                disp = (
                    _member_names.resolve_member_name(group_id, uid, event=event, fallback=uid[:8])
                    if _member_names is not None
                    else uid[:8]
                )
                return uid, disp, None, known_brief

        clean = _MENTION_TAG_RE.sub(" ", raw).strip().lstrip("@").strip()
        if not clean:
            if len(ev_mentions) == 1:
                uid = ev_mentions[0]
                disp = (
                    _member_names.resolve_member_name(group_id, uid, event=event, fallback=uid[:8])
                    if _member_names is not None
                    else uid[:8]
                )
                return uid, disp, None, known_brief
            if len(ev_mentions) > 1:
                return None, "", "消息中同时 @ 了多位群友，请明确指定要为哪一位绑定。", known_brief
            return None, "", "请指定目标群友（可直接 @群友、填写群昵称或 32 位 QQ OpenID）。", known_brief

        if clean.lower() in {"me", "self", "我", "自己", "本人"}:
            sid = _get_sender_id(event)
            disp = (
                _member_names.resolve_member_name(group_id, sid, event=event, fallback="本人")
                if _member_names is not None
                else "本人"
            )
            return sid, disp, None, known_brief

        if _HEX32_RE.fullmatch(clean):
            disp = (
                _member_names.resolve_member_name(group_id, clean, event=event, fallback=clean[:8])
                if _member_names is not None
                else clean[:8]
            )
            return clean, disp, None, known_brief

        lower = clean.lower()
        exact = [m for m in known if any(n.lower() == lower for n in m["names"])]
        if len(exact) == 1:
            return exact[0]["openid"], exact[0]["name"], None, known_brief
        if len(exact) > 1:
            names_s = "、".join(f"{m['name']}({m['openid'][:8]})" for m in exact)
            return None, "", f"匹配到多位同名群友：{names_s}，请直接 @对方或提供 QQ OpenID。", known_brief

        partial = [m for m in known if any(lower in n.lower() for n in m["names"])]
        if len(partial) == 1:
            return partial[0]["openid"], partial[0]["name"], None, known_brief
        if len(partial) > 1:
            names_s = "、".join(m["name"] for m in partial)
            return None, "", f"「{clean}」匹配到多位群友（{names_s}），请写全群昵称或直接 @对方。", known_brief

        known_names = "、".join(m["name"] for m in known[:12]) or "暂无缓存"
        return (
            None,
            "",
            f"未在群成员缓存中找到「{clean}」。请直接 @该群友，或使用当前已知群昵称：{known_names}。",
            known_brief,
        )

    async def _bind_with_hub(
        self,
        *,
        group_id: str,
        qq_openid: str,
        riot_id: str,
        puuid: str = "",
        share_to_group: bool = True,
    ) -> dict[str, Any]:
        name, tag = _parse_riot_id(riot_id)
        puuid_clean = (puuid or "").strip()
        if not name and not puuid_clean:
            raise ValueError("请提供有效的游戏名#标签（或已入库的游戏名），例如 RNGFaker#27202")

        async def _call(gname: str) -> dict[str, Any]:
            return await self._hub_request(
                "POST",
                "/api/v1/bot/bind",
                json_body={
                    "groupId": group_id,
                    "qqOpenid": qq_openid,
                    "gameName": gname,
                    "tagLine": tag,
                    "puuid": puuid_clean or None,
                    "shareToGroup": bool(share_to_group),
                },
            )

        try:
            return await _call(name)
        except RuntimeError as first_err:
            # Automatically retry spaced variants for short CJK Riot IDs like '救赎' -> '救 赎'
            if not puuid_clean and "HTTP 404" in str(first_err):
                for variant in _cjk_space_variants(name):
                    try:
                        return await _call(variant)
                    except RuntimeError:
                        continue
            raise first_err

    def _read_group_cfg(self, group_id: str) -> dict[str, Any]:
        cfg = dict(_DEFAULT_GROUP_CFG)
        path = self.data_dir / "orianna_groups.json"
        if path.is_file():
            try:
                raw = json.loads(path.read_text(encoding="utf-8-sig"))
                if isinstance(raw, dict):
                    g = raw.get(group_id) or raw.get("groups", {}).get(group_id)
                    if isinstance(g, dict):
                        cfg.update(g)
            except Exception as exc:
                logger.warning("读取 orianna_groups.json 失败: %s", exc)
        cfg["card_theme"] = resolve_theme(str(cfg.get("card_theme", "paper")))
        return cfg

    def _check_event_enabled(self, event: AstrMessageEvent) -> tuple[str | None, dict[str, Any], str | None]:
        self._ensure_bg_tasks()
        if _member_names is not None:
            try:
                _member_names.observe_event(event)
            except Exception:
                pass
        gid = _get_group_id(event)
        if not gid:
            return None, _DEFAULT_GROUP_CFG, "英雄联盟战绩服务仅支持在群聊中使用。"
        if not self._group_allowed(event):
            return None, _DEFAULT_GROUP_CFG, "当前群聊未在英雄联盟战绩插件白名单范围内。"
        gcfg = self._read_group_cfg(gid)
        if not gcfg.get("enabled", True):
            return None, gcfg, "本群已关闭英雄联盟战绩功能。"
        if not self.bot_token:
            return None, gcfg, "插件尚未配置 Orianna Hub 访问令牌。"
        return gid, gcfg, None

    # ------------------------------------------------------------------
    # HTTP Client to Orianna Hub
    # ------------------------------------------------------------------

    async def _session(self) -> aiohttp.ClientSession:
        if self._http is None or self._http.closed:
            timeout = aiohttp.ClientTimeout(total=15)
            self._http = aiohttp.ClientSession(timeout=timeout)
        return self._http

    async def _hub_request(
        self,
        method: str,
        path: str,
        *,
        params: dict[str, Any] | None = None,
        json_body: dict[str, Any] | None = None,
    ) -> dict[str, Any]:
        sess = await self._session()
        url = f"{self.hub_url}{path}"
        headers = {"X-Bot-Token": self.bot_token}
        clean_params = {k: str(v) for k, v in (params or {}).items() if v is not None}

        async with sess.request(
            method,
            url,
            headers=headers,
            params=clean_params or None,
            json=json_body,
        ) as resp:
            text = await resp.text()
            try:
                data = json.loads(text) if text else {}
            except json.JSONDecodeError:
                data = {"error": text}
            if resp.status >= 400:
                msg = data.get("error") if isinstance(data, dict) else text
                raise RuntimeError(f"战绩服务请求失败（HTTP {resp.status}）：{msg}")
            return data if isinstance(data, dict) else {"data": data}

    def _enrich_player_nickname(self, group_id: str, player: dict[str, Any] | None, event: Any = None) -> None:
        if not isinstance(player, dict) or _member_names is None:
            return
        qq = str(player.get("qqOpenid") or "").strip()
        if not qq:
            return
        try:
            nick = _member_names.resolve_member_name(group_id, qq, event=event, fallback="")
            if nick and nick != "群友":
                player["groupNickname"] = nick
        except Exception:
            pass

    async def _resolve_target_openid(
        self,
        event: AstrMessageEvent,
        group_id: str,
        target: str = "",
        mentioned: list[str] | None = None,
    ) -> tuple[str | None, str | None, bool]:
        """Resolve target -> (qq_openid, puuid, matched).

        Supports empty/'me'/'我', @mentions, QQ OpenID, Riot gameName#tag, and group nicknames.
        """
        raw_clean = _MENTION_TAG_RE.sub(" ", str(target or "")).strip().lstrip("@").strip()
        sender = _get_sender_id(event)

        if not raw_clean:
            if mentioned:
                return mentioned[0], None, True
            return sender, None, True
        if raw_clean.lower() in {"me", "self", "我", "自己", "本人"}:
            return sender, None, True

        # Check explicit mention tag inside target string
        m = _MENTION_TAG_RE.search(str(target or ""))
        if m:
            uid = m.group("qbid") or m.group("angleid") or ""
            if uid:
                return uid, None, True

        if _HEX32_RE.fullmatch(raw_clean):
            return raw_clean, None, True

        try:
            res = await self._hub_request("GET", f"/api/v1/bot/group/{quote(group_id)}/members")
            members = res.get("members") or []
        except Exception as exc:
            logger.debug("查询群成员列表失败: %s", exc)
            members = []

        lower = raw_clean.lower()
        # 1. Exact OpenID or Riot gameName / gameName#tag match
        for mem in members:
            qq = str(mem.get("qqOpenid") or "")
            if qq == raw_clean:
                return qq, mem.get("puuid"), True
        for mem in members:
            gname = str(mem.get("gameName") or "").lower()
            full = f"{gname}#{str(mem.get('tagLine') or '').lower()}"
            if lower == gname or lower == full:
                return mem.get("qqOpenid"), mem.get("puuid"), True
        # 2. Group nickname / alias match via member_names
        if _member_names is not None:
            for mem in members:
                qq = str(mem.get("qqOpenid") or "")
                if not qq:
                    continue
                nick = _member_names.resolve_member_name(group_id, qq, event=event, fallback="")
                if nick and (lower == nick.lower() or lower in nick.lower()):
                    return qq, mem.get("puuid"), True
        # 3. Substring match on Riot gameName
        for mem in members:
            gname = str(mem.get("gameName") or "").lower()
            if gname and lower in gname:
                return mem.get("qqOpenid"), mem.get("puuid"), True

        return raw_clean, None, False

    # ------------------------------------------------------------------
    # Ligne Claire PNG card attachment lifecycle (zero temp files)
    # ------------------------------------------------------------------

    def _prune_pending(self) -> None:
        now = time.monotonic()
        expired = [k for k, (ts, _) in self._pending_cards.items() if now - ts > _PENDING_TTL_SECS]
        for k in expired:
            self._pending_cards.pop(k, None)

    async def _render_card_png(self, html_doc: str, *, width: int = 840) -> bytes | None:
        if AstrImage is None:
            return None
        return await self.renderer.render_png(
            html_doc,
            star=self,
            timeout=self.card_timeout,
            width=width,
        )

    async def _queue_card_for_event(
        self,
        event: AstrMessageEvent,
        html_doc: str,
        *,
        width: int = 840,
    ) -> bool:
        if AstrImage is None:
            return False
        png = await self._render_card_png(html_doc, width=width)
        if not png:
            return False

        self._prune_pending()
        key = _event_key(event)
        _, existing = self._pending_cards.get(key, (time.monotonic(), []))
        if len(existing) >= _MAX_CARDS_PER_TURN:
            return False
        existing = list(existing)
        existing.append(png)
        self._pending_cards[key] = (time.monotonic(), existing)
        return True

    @_on_decorating_result()
    async def on_decorating_result(self, event: AstrMessageEvent) -> None:
        self._prune_pending()
        key = _event_key(event)
        entry = self._pending_cards.pop(key, None)
        if not entry or AstrImage is None:
            return
        result = event.get_result()
        if result is None or not hasattr(result, "chain") or result.chain is None:
            return
        _, png_list = entry
        for png in png_list:
            if not png:
                continue
            # Send each Ligne Claire PNG card as a standalone image-only message so QQ Official
            # never downgrades the accompanying Markdown text reply from msg_type=2 to msg_type=7.
            try:
                await event.send(MessageChain(chain=[AstrImage.fromBytes(png)]).use_markdown(False))
            except Exception as exc:
                logger.warning("独立发送 Orianna 图卡失败，跳过附带: %s", exc)

    @_after_message_sent()
    async def after_message_sent(self, event: AstrMessageEvent) -> None:
        self._pending_cards.pop(_event_key(event), None)

    def _build_chain(self, text: str, png: bytes | None = None) -> MessageChain:
        comps: list[Any] = []
        if png and AstrImage is not None:
            comps.append(AstrImage.fromBytes(png))
        if text and AstrPlain is not None:
            comps.append(AstrPlain(text))
        return MessageChain(chain=comps).use_markdown(False)

    async def _send_command_reply(
        self,
        event: AstrMessageEvent,
        text: str,
        *,
        html_doc: str | None = None,
        width: int = 840,
    ) -> None:
        skip_img = bool(
            _plugin_bridge is not None and _plugin_bridge.should_skip_visual_render(event)
        )
        png: bytes | None = None
        if html_doc and not skip_img:
            png = await self._render_card_png(html_doc, width=width)
        await event.send(self._build_chain(text, png))

    # ------------------------------------------------------------------
    # Dynamic LLM Tool Exposure (aligned with group_shell on_llm_request)
    # Ensures newly added lol_* tools are always visible in authorized
    # groups even when a Persona specifies a static tool allowlist, and
    # strictly strips LOL tools outside allowed groups / admin tools for
    # non-superusers.
    # ------------------------------------------------------------------

    @_on_llm_request(priority=8500)
    async def expose_lol_tools(self, event: AstrMessageEvent, req: _AstrProviderRequest) -> None:
        gid = _get_group_id(event)
        allowed = bool(gid and self._group_allowed(event) and self.bot_token)
        if allowed:
            gcfg = self._read_group_cfg(gid)
            allowed = bool(gcfg.get("enabled", True))

        if not allowed:
            if getattr(req, "func_tool", None) is not None:
                for name in _ORIANNA_ALL_TOOL_NAMES:
                    try:
                        req.func_tool.remove_tool(name)
                    except Exception:
                        pass
            return

        tool_mgr = getattr(self.context, "get_llm_tool_manager", lambda: None)()
        if tool_mgr is None:
            return

        if getattr(req, "func_tool", None) is None and _AstrToolSet is not None:
            req.func_tool = _AstrToolSet()
        toolset = getattr(req, "func_tool", None)
        if toolset is None:
            return

        is_admin = self._is_superuser(event)
        for name in _ORIANNA_USER_TOOL_NAMES:
            tool = tool_mgr.get_func(name)
            if tool is not None and getattr(tool, "active", True):
                if toolset.get_tool(name) is None:
                    toolset.add_tool(tool)

        for name in _ORIANNA_ADMIN_TOOL_NAMES:
            if is_admin:
                tool = tool_mgr.get_func(name)
                if tool is not None and getattr(tool, "active", True):
                    if toolset.get_tool(name) is None:
                        toolset.add_tool(tool)
            else:
                try:
                    toolset.remove_tool(name)
                except Exception:
                    pass

        req.system_prompt = (req.system_prompt or "") + (
            "\n[Orianna LOL 战绩工具路由] "
            "查自定义字段/装备ID(含重伤/破盾与敌方治疗护盾 enemy_* / has_anti_heal / has_anti_shield)先调 lol_metrics_schema，严禁盲猜字段试探 lol_craft_plugin；"
            "跨对局十人敌我上下文统计（如近100场海克斯大乱斗对面高治疗/高护盾出重伤破盾排行）优先调 lol_match_context_dataset（静默不刷图卡，自动汇总榜单并写入 group_shell /workspace 供 Python 深挖）；"
            "纯个人/聚合自定义查询用 lol_query_dataset（支持 enemy_*/ally_*/has_anti_heal/has_anti_shield/filters.conditions/CASE WHEN）；"
            "仅当需正式发图卡时再调 lol_craft_plugin(attach_card=True)，静默试跑务必传 dry_run=True 或 attach_card=False。"
        )

    # ------------------------------------------------------------------
    # LLM Tools for @小乐 natural-language invocation (zh-CN localized)
    # ------------------------------------------------------------------

    @filter.llm_tool(name="lol_recent_matches")
    async def lol_recent_matches(
        self,
        event: AstrMessageEvent,
        target: str = "",
        queue_id: int = 0,
        count: int = 10,
        attach_card: bool = True,
    ) -> str:
        """查询本群已授权成员的英雄联盟近期战绩，并可选附带 Ligne Claire 清线风高清中文战绩图卡。

        Args:
            target(string): 目标玩家，留空表示提问者本人，也可填 QQ OpenID、群昵称或已绑定的 Riot 游戏名。
            queue_id(number): 可选游戏模式筛选（420单双排/440灵活/450大乱斗/1700斗魂/2400海克斯乱斗），0表示全部。
            count(number): 查询最近场次数量（默认 10，最多 20）。
            attach_card(boolean): 是否附带发送战绩图卡（默认 true；仅做静默数据检索时请传 false 避免刷屏）。
        """
        gid, gcfg, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)

        qq_openid, puuid, matched = await self._resolve_target_openid(event, gid, target)
        if target.strip() and not matched:
            return json.dumps(
                {"error": f"本群未找到名为「{target.strip()}」的已绑定成员，请确认对方已发送 /lol 绑定 游戏名#标签。"},
                ensure_ascii=False,
            )

        want_card = bool(attach_card)
        params: dict[str, Any] = {
            "count": max(1, min(20, int(count or 10))),
            "createShare": "true" if want_card else "false",
        }
        if puuid:
            params["puuid"] = puuid
        elif qq_openid:
            params["qqOpenid"] = qq_openid
        if queue_id and int(queue_id) > 0:
            params["queueId"] = int(queue_id)

        try:
            data = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/recent", params=params)
        except Exception as exc:
            return json.dumps({"error": str(exc)}, ensure_ascii=False)

        if data.get("status") != "available":
            return json.dumps(data, ensure_ascii=False)

        self._enrich_player_nickname(gid, data.get("player"), event=event)
        attached = False
        if want_card:
            card_html = render_recent_matches_html(data, theme=gcfg["card_theme"])
            attached = await self._queue_card_for_event(event, card_html, width=780)

        max_items = max(1, min(20, int(count or 10)))
        compact_matches = [_localize_match_summary_item(m) for m in (data.get("matches") or [])[:max_items]]
        summary = dict(data.get("summary") or {})
        summary["avgDamageText"] = fmt_num_zh(summary.get("avgDamage", 0))
        summary["winRatePercent"] = round(float(summary.get("winRate", 0)) * 100, 1)

        return json.dumps(
            {
                "cardAttached": attached,
                "hint": (
                    "战绩清线风中文图卡将作为独立图片消息发送。请仅输出纯文本/Markdown（严禁图文混排或内联图片，否则 QQ 无法渲染 Markdown），使用简体中文做 2-3 句风趣锐评并附上链接。"
                    if attached
                    else "已静默返回战绩数据（未附带图卡），可继续分析或按需回复。"
                ),
                "player": data.get("player", {}).get("gameName"),
                "tagLine": data.get("player", {}).get("tagLine"),
                "summary": summary,
                "matches": compact_matches,
                "latestMatchShareUrl": data.get("latestMatchShareUrl"),
            },
            ensure_ascii=False,
        )

    @filter.llm_tool(name="lol_match_review")
    async def lol_match_review(
        self,
        event: AstrMessageEvent,
        platform_id: str = "",
        game_id: int = 0,
        target: str = "",
        attach_card: bool = True,
    ) -> str:
        """获取一场英雄联盟对局的十人完整战报（含十人出装、召唤师技能、天赋符文/海克斯强化、双方禁用与地图资源统计）与时间线总览，可选附带 Ligne Claire 十人中文复盘图卡和分享链接。

        Args:
            platform_id(string): 大区平台 ID（如 TENCENT_TJ101）；若留空则自动取 target 最近一局。
            game_id(number): 对局 ID；若为 0 则自动取 target 最近一局。
            target(string): 当未指定 game_id 时，用于定位哪位群友的最近一局（留空代表提问者本人）。
            attach_card(boolean): 是否附带发送十人复盘图卡（默认 true；仅做静默数据核查时请传 false 避免刷屏；多场批量统计请直接用 lol_match_context_dataset）。
        """
        gid, gcfg, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)

        pid = (platform_id or "").strip()
        try:
            gm_id = int(float(game_id or 0))
        except (TypeError, ValueError):
            return json.dumps({"error": f"无效的 game_id 参数：{game_id!r}"}, ensure_ascii=False)

        if not pid or gm_id <= 0:
            qq_openid, puuid, matched = await self._resolve_target_openid(event, gid, target)
            if target.strip() and not matched:
                return json.dumps(
                    {"error": f"本群未找到名为「{target.strip()}」的已绑定成员。"},
                    ensure_ascii=False,
                )
            qparams: dict[str, Any] = {"count": 20 if gm_id > 0 else 1, "createShare": "false"}
            if puuid:
                qparams["puuid"] = puuid
            elif qq_openid:
                qparams["qqOpenid"] = qq_openid
            try:
                rec = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/recent", params=qparams)
            except Exception as exc:
                return json.dumps({"error": str(exc)}, ensure_ascii=False)
            if rec.get("status") != "available":
                return json.dumps(rec, ensure_ascii=False)
            matches = rec.get("matches") or []
            if not matches:
                return json.dumps({"error": "暂未找到该成员的对局记录"}, ensure_ascii=False)
            if gm_id > 0 and not pid:
                hit = next((m for m in matches if int(m.get("game_id") or 0) == gm_id), None)
                if not hit:
                    return json.dumps(
                        {"error": f"未在近期对局中找到对局 #{gm_id}，请同时提供 platform_id。"},
                        ensure_ascii=False,
                    )
                pid = str(hit.get("platform_id") or "")
            else:
                first = matches[0]
                pid = str(first.get("platform_id") or "")
                gm_id = int(first.get("game_id") or 0)

        try:
            data = await self._hub_request(
                "GET", f"/api/v1/bot/group/{quote(gid)}/match/{quote(pid)}/{gm_id}"
            )
        except Exception as exc:
            return json.dumps({"error": str(exc)}, ensure_ascii=False)

        attached = False
        if bool(attach_card):
            card_html = render_match_review_html(data, theme=gcfg["card_theme"])
            attached = await self._queue_card_for_event(event, card_html, width=840)

        localized = _localize_match_review_for_llm(data)
        localized["cardAttached"] = attached
        if not attached:
            localized["hint"] = (
                "已静默返回十人完整战报（未附带图卡）。未授权路人勿猜测真实身份。"
            )
        elif localized.get("hasTimeline"):
            localized["hint"] = (
                "十人复盘清线风中文图卡将作为独立图片消息发送，已包含紧凑时间线总览（含一血、经济拐点与资源团索引）。请仅输出纯文本/Markdown（严禁图文混排或内联图片）。"
                "如需进一步追问对线期(5/10/14分)、某场资源团细节、个人出装/视野/阵亡诊断，"
                "请按需调用 lol_timeline_laning / lol_timeline_objectives / lol_timeline_turning_points / lol_timeline_player_pacing。"
            )
        else:
            localized["hint"] = (
                "十人复盘清线风中文图卡将作为独立图片消息发送（该局暂未采集时间线）。请仅输出纯文本/Markdown（严禁图文混排或内联图片），默认使用简体中文（英雄名与模式名一律使用中文），"
                "基于真实 KDA、伤害、经济、视野给出锐评复盘，未授权路人勿猜测真实身份。"
            )
        return json.dumps(localized, ensure_ascii=False)

    async def _resolve_timeline_match_target(
        self,
        event: AstrMessageEvent,
        gid: str,
        platform_id: str,
        game_id: Any,
        target: str,
    ) -> tuple[str, int, str | None, str | None, list[dict[str, Any]], str | None]:
        """Resolve (platform_id, game_id, qq_openid, puuid, recent_with_timeline, error_json)."""
        pid = (platform_id or "").strip()
        try:
            gm_id = int(float(game_id or 0))
        except (TypeError, ValueError):
            return (
                "",
                0,
                None,
                None,
                [],
                json.dumps({"error": f"无效的 game_id 参数：{game_id!r}"}, ensure_ascii=False),
            )

        qq_openid, puuid, matched = await self._resolve_target_openid(event, gid, target)
        if str(target or "").strip() and not matched:
            return (
                "",
                0,
                None,
                None,
                [],
                json.dumps(
                    {"error": f"本群未找到名为「{target.strip()}」的已绑定成员。"},
                    ensure_ascii=False,
                ),
            )

        recent_with_tl: list[dict[str, Any]] = []
        if not pid or gm_id <= 0:
            qparams: dict[str, Any] = {"count": 20 if gm_id > 0 else 5, "createShare": "false"}
            if puuid:
                qparams["puuid"] = puuid
            elif qq_openid:
                qparams["qqOpenid"] = qq_openid
            try:
                rec = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/recent", params=qparams)
            except Exception as exc:
                return "", 0, qq_openid, puuid, [], json.dumps({"error": str(exc)}, ensure_ascii=False)
            if rec.get("status") != "available":
                return "", 0, qq_openid, puuid, [], json.dumps(rec, ensure_ascii=False)
            matches = rec.get("matches") or []
            if not matches:
                return "", 0, qq_openid, puuid, [], json.dumps({"error": "暂未找到该成员的对局记录"}, ensure_ascii=False)
            for m in matches:
                if m.get("hasTimeline"):
                    recent_with_tl.append(
                        {
                            "platformId": m.get("platform_id"),
                            "gameId": m.get("game_id"),
                            "champion": champion_zh(m.get("champion_id"), m.get("champion_name")),
                            "queue": queue_zh(m.get("queue_id"), m.get("game_mode")),
                            "playedAt": _fmt_played_at_bj(m.get("game_creation")),
                        }
                    )
            if gm_id > 0 and not pid:
                hit = next((m for m in matches if int(m.get("game_id") or 0) == gm_id), None)
                if not hit:
                    return (
                        "",
                        0,
                        qq_openid,
                        puuid,
                        recent_with_tl,
                        json.dumps(
                            {"error": f"未在近期对局中找到对局 #{gm_id}，请同时提供 platform_id。"},
                            ensure_ascii=False,
                        ),
                    )
                pid = str(hit.get("platform_id") or "")
            else:
                first = matches[0]
                pid = str(first.get("platform_id") or "")
                gm_id = int(first.get("game_id") or 0)

        return pid, gm_id, qq_openid, puuid, recent_with_tl, None

    async def _call_timeline_slice(
        self,
        event: AstrMessageEvent,
        slice_name: str,
        *,
        platform_id: str = "",
        game_id: Any = 0,
        target: str = "",
        extra_params: dict[str, Any] | None = None,
        pass_target_identity: bool = False,
    ) -> tuple[dict[str, Any] | None, str | None]:
        gid, _, err = self._check_event_enabled(event)
        if err or not gid:
            return None, json.dumps({"error": err}, ensure_ascii=False)

        explicit_target = bool(str(target or "").strip())
        try:
            explicit_match = bool((platform_id or "").strip()) and int(float(game_id or 0)) > 0
        except (TypeError, ValueError):
            explicit_match = False

        pid, gm_id, qq_openid, puuid, recent_with_tl, res_err = await self._resolve_timeline_match_target(
            event, gid, platform_id, game_id, target
        )
        if res_err:
            return None, res_err

        params: dict[str, Any] = dict(extra_params or {})
        if pass_target_identity:
            if explicit_target or not explicit_match:
                if puuid:
                    params["puuid"] = puuid
                elif qq_openid:
                    params["qqOpenid"] = qq_openid
            elif qq_openid:
                # Caller passed an explicit (platform_id, game_id) without naming a target:
                # prefer sender if they participated & shared, else fall back to match's group member.
                params["preferQqOpenid"] = qq_openid

        try:
            raw = await self._hub_request(
                "GET",
                f"/api/v1/bot/group/{quote(gid)}/match/{quote(pid)}/{gm_id}/timeline/{slice_name}",
                params=params or None,
            )
        except Exception as exc:
            return None, json.dumps({"error": str(exc)}, ensure_ascii=False)

        if raw.get("status") != "available":
            if raw.get("status") == "no_timeline" and recent_with_tl:
                raw["recentMatchesWithTimeline"] = recent_with_tl[:3]
                raw["hint"] = "最新一局尚未采集时间线，但 recentMatchesWithTimeline 中列出了近期已有时间线的对局 ID，可改用对应 game_id 分析或提醒用户在桌面端同步。"
            return None, json.dumps(raw, ensure_ascii=False)

        return raw, None

    @filter.llm_tool(name="lol_timeline_overview")
    async def lol_timeline_overview(
        self,
        event: AstrMessageEvent,
        target: str = "",
        platform_id: str = "",
        game_id: int = 0,
    ) -> str:
        """获取单局游戏的高压缩「时间线全局节奏总览」（低 token）：含经济差峰值、一血 mm:ss、对线期一句话概况、经济拐点 Top 3 与全部资源团索引列表。适合作为深入复盘第一步，定位关键时间段后再按需调用专项切片工具。

        Args:
            target(string): 目标群友（未填 game_id 时定位其最近一局；留空代表提问者本人）。
            platform_id(string): 可选大区平台 ID（如 TENCENT_HN1）。
            game_id(number): 可选对局 ID（为 0 则自动取 target 最近一局）。
        """
        raw, err_json = await self._call_timeline_slice(
            event, "overview", platform_id=platform_id, game_id=game_id, target=target
        )
        if err_json or raw is None:
            return err_json or json.dumps({"error": "获取时间线总览失败"}, ensure_ascii=False)

        out = format_overview_slice(raw.get("data") or {}, raw.get("matchInfo"))
        out["hint"] = (
            "已返回低 token 预计算时间线总览（切勿假设未返回的原始明细）。"
            "若需追问某一路对线差请调 lol_timeline_laning；查某场龙/先锋/巢虫团细节请调 lol_timeline_objectives(fight_index=对应id)；"
            "查经济拐点原因请调 lol_timeline_turning_points；查个人出装/视野/阵亡诊断请调 lol_timeline_player_pacing。"
        )
        return json.dumps(out, ensure_ascii=False)

    @filter.llm_tool(name="lol_timeline_laning")
    async def lol_timeline_laning(
        self,
        event: AstrMessageEvent,
        target: str = "",
        position: str = "",
        platform_id: str = "",
        game_id: int = 0,
    ) -> str:
        """获取单局游戏的「对线期结构化切片」（5/10/14 分钟对位经济/经验/补刀与兵线野怪拆分、塔皮镀层、一血与 14 分钟前单杀 mm:ss 及致死伤害来源、6 级节点对比）。

        Args:
            target(string): 目标群友（留空代表提问者本人；若仅想看某一路也可配合 position 使用）。
            position(string): 可选分路筛选（上单/打野/中单/下路/辅助 或 TOP/JUNGLE/MIDDLE/BOTTOM/UTILITY），留空返回全部对位。
            platform_id(string): 可选大区平台 ID。
            game_id(number): 可选对局 ID（为 0 则自动取 target 最近一局）。
        """
        extra: dict[str, Any] = {}
        pos_raw = str(position or "").strip()
        if pos_raw:
            mapped = _POSITION_FILTER_MAP.get(pos_raw) or _POSITION_FILTER_MAP.get(pos_raw.upper()) or pos_raw.upper()
            extra["position"] = mapped

        raw, err_json = await self._call_timeline_slice(
            event,
            "laning",
            platform_id=platform_id,
            game_id=game_id,
            target=target,
            extra_params=extra,
            pass_target_identity=bool(str(target or "").strip() and not pos_raw),
        )
        if err_json or raw is None:
            return err_json or json.dumps({"error": "获取对线期切片失败"}, ensure_ascii=False)

        out = format_laning_slice(raw.get("data") or {}, raw.get("matchInfo"))
        out["hint"] = "已返回 5/10/14 分钟对线期结构化结算，请用中文结合具体分钟节点、镀层与对位差给出简明复盘建议。"
        return json.dumps(out, ensure_ascii=False)

    @filter.llm_tool(name="lol_timeline_objectives")
    async def lol_timeline_objectives(
        self,
        event: AstrMessageEvent,
        objective: str = "",
        fight_index: int = 0,
        target: str = "",
        platform_id: str = "",
        game_id: int = 0,
    ) -> str:
        """获取单局游戏的「资源团聚类复盘切片」（大小龙/虚空巢虫/峡谷先锋/厄塔汗前后 ±45s 团战聚类：精确 mm:ss、团前 60s 视野动作、出装/未花金币告警、先手阵亡者及致死伤害来源 Top 3、团后 60s 拆塔收益）。支持按资源名或团战序号精准筛选以节省 token。

        Args:
            objective(string): 可选资源过滤（如 小龙/大龙/巢虫/先锋/厄塔汗 或 DRAGON/BARON/HORDE/HERALD/ATAKHAN），留空返回全部资源团。
            fight_index(number): 可选资源团编号（来自 lol_timeline_overview 的 objectiveFights[].id），填正整数仅拉取该场团战以极度节省 token。
            target(string): 目标群友（未指定 game_id 时定位其最近一局；留空代表提问者本人）。
            platform_id(string): 可选大区平台 ID。
            game_id(number): 可选对局 ID（为 0 则自动取 target 最近一局）。
        """
        extra: dict[str, Any] = {}
        if str(objective or "").strip():
            extra["objective"] = str(objective).strip()
        try:
            fight_idx = int(float(fight_index or 0))
        except (TypeError, ValueError):
            return json.dumps({"error": f"无效的 fight_index 参数：{fight_index!r}"}, ensure_ascii=False)
        if fight_idx > 0:
            extra["fightIndex"] = fight_idx

        raw, err_json = await self._call_timeline_slice(
            event,
            "objectives",
            platform_id=platform_id,
            game_id=game_id,
            target=target,
            extra_params=extra,
        )
        if err_json or raw is None:
            return err_json or json.dumps({"error": "获取资源团切片失败"}, ensure_ascii=False)

        out = format_objectives_slice(
            raw.get("data") or {},
            raw.get("matchInfo"),
            single_fight=fight_idx > 0,
        )
        out["hint"] = (
            "已返回按 ±45s 空间聚类的资源团结构化结论。请重点结合 mm:ss 时间点、团前 60s 视野布置、未花金币风险、先手阵亡者与伤害来源、"
            "以及团后拆塔收益给出具体可执行的复盘建议（若 hasRichEvents=false 说明该局为旧版基础时间线，无眼位/装备明细，切勿编造）。"
        )
        return json.dumps(out, ensure_ascii=False)

    @filter.llm_tool(name="lol_timeline_turning_points")
    async def lol_timeline_turning_points(
        self,
        event: AstrMessageEvent,
        target: str = "",
        platform_id: str = "",
        game_id: int = 0,
    ) -> str:
        """获取单局游戏的「经济拐点 Top 3 诊断」（自动定位全场经济差波动最大的 3 个非重叠时间窗口，精确到 mm:ss，归因击杀、终结赏金、地图资源、推塔与先手阵亡者）。

        Args:
            target(string): 目标群友（未指定 game_id 时定位其最近一局；留空代表提问者本人）。
            platform_id(string): 可选大区平台 ID。
            game_id(number): 可选对局 ID（为 0 则自动取 target 最近一局）。
        """
        raw, err_json = await self._call_timeline_slice(
            event, "turning-points", platform_id=platform_id, game_id=game_id, target=target
        )
        if err_json or raw is None:
            return err_json or json.dumps({"error": "获取经济拐点切片失败"}, ensure_ascii=False)

        out = format_turning_points_slice(raw.get("data") or {}, raw.get("matchInfo"))
        out["hint"] = "已返回全场 Top 3 经济拐点结构化归因，请按胜负手重要程度用中文复盘转折原因。"
        return json.dumps(out, ensure_ascii=False)

    @filter.llm_tool(name="lol_timeline_player_pacing")
    async def lol_timeline_player_pacing(
        self,
        event: AstrMessageEvent,
        target: str = "",
        platform_id: str = "",
        game_id: int = 0,
    ) -> str:
        """获取某位群友在单局中的「个人节奏、出装、视野与阵亡诊断切片」（成装与鞋子 mm:ss 节奏、6/11/16 级到达时间及与对位差、分阶段插排眼、未花金币滞留告警、每次阵亡的 mm:ss/位置/致死伤害来源 Top 3/是否临近资源团、个人高光时刻）。

        Args:
            target(string): 目标群友（留空代表提问者本人，也可填群昵称/Riot 名/OpenID）。
            platform_id(string): 可选大区平台 ID。
            game_id(number): 可选对局 ID（为 0 则自动取 target 最近一局）。
        """
        raw, err_json = await self._call_timeline_slice(
            event,
            "player",
            platform_id=platform_id,
            game_id=game_id,
            target=target,
            pass_target_identity=True,
        )
        if err_json or raw is None:
            return err_json or json.dumps({"error": "获取个人节奏切片失败"}, ensure_ascii=False)

        out = format_player_pacing_slice(raw.get("data") or {}, raw.get("matchInfo"))
        out["hint"] = (
            "已返回该玩家的个人时间线节奏与阵亡诊断。请像掌盟教练一样结合具体 mm:ss 节点、"
            "成装时间、6/11/16 级快慢、未花金币滞留与关键阵亡原因给出针对性改进建议。"
        )
        return json.dumps(out, ensure_ascii=False)

    @filter.llm_tool(name="lol_squad_synergy")
    async def lol_squad_synergy(
        self,
        event: AstrMessageEvent,
        target: str = "",
        limit_games: int = 100,
        attach_card: bool = True,
    ) -> str:
        """查询某位群友与本群其他已授权群友的开黑同队胜率与 KDA 羁绊榜，可选附带 Ligne Claire 中文羁绊图卡。

        Args:
            target(string): 目标群友，留空表示提问者本人。
            limit_games(number): 统计最近多少场对局（默认 100）。
            attach_card(boolean): 是否附带发送羁绊图卡（默认 true；静默查询时传 false）。
        """
        gid, gcfg, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)

        qq_openid, _, matched = await self._resolve_target_openid(event, gid, target)
        if target.strip() and not matched:
            return json.dumps(
                {"error": f"本群未找到名为「{target.strip()}」的已绑定成员。"},
                ensure_ascii=False,
            )
        try:
            data = await self._hub_request(
                "GET",
                f"/api/v1/bot/group/{quote(gid)}/synergy",
                params={"qqOpenid": qq_openid or _get_sender_id(event), "limitGames": limit_games},
            )
        except Exception as exc:
            return json.dumps({"error": str(exc)}, ensure_ascii=False)

        if data.get("status") != "available":
            return json.dumps(data, ensure_ascii=False)

        attached = False
        if bool(attach_card):
            card_html = render_synergy_html(data, theme=gcfg["card_theme"])
            attached = await self._queue_card_for_event(event, card_html, width=780)
        data["cardAttached"] = attached
        data["hint"] = (
            "开黑羁绊清线风中文图卡将作为独立图片消息发送。请仅输出纯文本/Markdown（严禁图文混排），使用简体中文做简短点评。"
            if attached
            else "已静默返回开黑羁绊数据（未附带图卡）。"
        )
        return json.dumps(data, ensure_ascii=False)

    @filter.llm_tool(name="lol_compare_players")
    async def lol_compare_players(
        self,
        event: AstrMessageEvent,
        targets: str = "all",
        queue_id: int = 0,
        limit: int = 20,
        attach_card: bool = True,
    ) -> str:
        """横向多维对比多位本群已授权群友的英雄联盟数据（胜率/KDA/分均伤/分均经济/视野/参团），可选附带 Ligne Claire 雷达对比图卡和交互链接。

        Args:
            targets(string): 逗号分隔的群友名字或 QQ OpenID；填 'all' 对比本群所有已授权成员。
            queue_id(number): 可选模式筛选（0为全部）。
            limit(number): 每位玩家采样最近场次（默认 20）。
            attach_card(boolean): 是否附带发送对比图卡（默认 true；静默查询时传 false）。
        """
        gid, gcfg, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)

        try:
            members_res = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/members")
            members = members_res.get("members") or []
        except Exception as exc:
            return json.dumps({"error": str(exc)}, ensure_ascii=False)

        openids: list[str] = []
        if not targets or targets.strip().lower() in {"all", "全部", "所有人"}:
            openids = [m["qqOpenid"] for m in members if m.get("qqOpenid")][:6]
        else:
            for item in re.split(r"[,，\s]+", targets.strip()):
                if not item:
                    continue
                qq, _, matched = await self._resolve_target_openid(event, gid, item)
                if matched and qq and qq not in openids:
                    openids.append(qq)

        if not openids:
            return json.dumps({"error": "未找到可对比的已授权群友"}, ensure_ascii=False)

        body: dict[str, Any] = {"qqOpenids": openids, "limit": max(5, min(100, int(limit or 20)))}
        if queue_id and int(queue_id) > 0:
            body["queueId"] = int(queue_id)

        try:
            data = await self._hub_request("POST", f"/api/v1/bot/group/{quote(gid)}/compare", json_body=body)
        except Exception as exc:
            return json.dumps({"error": str(exc)}, ensure_ascii=False)

        attached = False
        if bool(attach_card) and data.get("status") == "available" and data.get("datasets"):
            card_html = render_compare_html(data, theme=gcfg["card_theme"])
            attached = await self._queue_card_for_event(event, card_html, width=820)

        data["cardAttached"] = attached
        data["hint"] = (
            "多维战力对比清线风中文图卡将作为独立图片消息发送。请仅输出纯文本/Markdown（严禁图文混排），用简体中文做简明对比点评并附上交互链接。"
            if attached
            else "已静默返回多人战力对比数据（未附带图卡）。"
        )
        return json.dumps(data, ensure_ascii=False)

    async def _resolve_multi_targets(
        self,
        event: AstrMessageEvent,
        group_id: str,
        targets: str = "",
    ) -> tuple[list[str], bool, list[str]]:
        """Resolve targets string into (qq_openids, all_members, unmatched_tokens).

        Supports empty (sender), 'all'/'全部' (all authorized group members),
        or comma/dunhao-separated names/OpenIDs (preserving Riot names with spaces).
        """
        raw = str(targets or "").strip()
        if not raw:
            sender = _get_sender_id(event)
            return ([sender] if sender else []), False, []

        if raw.lower() in {"all", "全部", "所有人", "全群", "大家", "*"}:
            return [], True, []

        openids: list[str] = []
        unmatched: list[str] = []
        segments = [seg.strip() for seg in re.split(r"[,，、;；\n]+", raw) if seg.strip()]
        for seg in segments:
            qq, _, ok = await self._resolve_target_openid(event, group_id, seg)
            if ok and qq:
                if qq not in openids:
                    openids.append(qq)
                continue
            if " " in seg:
                sub_tokens = [tok.strip() for tok in seg.split() if tok.strip()]
                sub_resolved: list[str] = []
                all_sub_ok = True
                for sub_tok in sub_tokens:
                    sqq, _, sok = await self._resolve_target_openid(event, group_id, sub_tok)
                    if sok and sqq:
                        sub_resolved.append(sqq)
                    else:
                        all_sub_ok = False
                        break
                if all_sub_ok and sub_resolved:
                    for sqq in sub_resolved:
                        if sqq not in openids:
                            openids.append(sqq)
                    continue
            unmatched.append(seg)

        return openids[:12], False, unmatched

    async def _stage_dataset_for_group_shell(
        self,
        event: AstrMessageEvent,
        payload: dict[str, Any],
    ) -> tuple[str | None, str | None, str | None]:
        """Stage a JSON dataset into group_shell's persistent /workspace via its authorized broker.

        Returns (workspace_path, file_name, fallback_reason).
        """
        if not callable(_agent_scope):
            return None, None, "当前会话未加载 group_shell 授权模块，已直接返回内联数据。"
        try:
            scope = _agent_scope(event)
        except Exception:
            scope = None
        if scope is None or not getattr(scope, "broker_key", None):
            return None, None, "当前会话未获 group_shell 隔离工作区授权，已直接返回内联数据。"

        open_unix = getattr(asyncio, "open_unix_connection", None)
        if not callable(open_unix) or not Path(_GROUP_SHELL_SOCKET).exists():
            return None, None, "未检测到 group_shell 工作区通道，已直接返回内联数据。"

        raw_bytes = json.dumps(payload, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
        if len(raw_bytes) > _GROUP_SHELL_MAX_BYTES:
            return None, None, "数据集超过 7 MiB 上限，请减少 max_rows_per_player 或收紧筛选条件。"

        fname = f"orianna_data_{uuid.uuid4().hex[:8]}.json"
        job = {
            "command": "true",
            "scope": scope.broker_key,
            "input": {
                "name": fname,
                "data": base64.b64encode(raw_bytes).decode("ascii"),
            },
        }
        writer = None
        try:
            async with asyncio.timeout(15):
                reader, writer = await open_unix(
                    _GROUP_SHELL_SOCKET, limit=_GROUP_SHELL_MAX_BYTES * 2
                )
                writer.write(json.dumps(job).encode("utf-8") + b"\n")
                await writer.drain()
                line = await reader.readline()
            res = json.loads(line.decode("utf-8")) if line else {}
            if isinstance(res, dict) and res.get("exit") == 0:
                return f"/workspace/{fname}", fname, None
            err_msg = (res.get("error") or res.get("limit") or "写入工作区失败") if isinstance(res, dict) else "写入工作区失败"
            return None, None, f"写入 group_shell 工作区失败（{err_msg}），已回退内联数据。"
        except Exception as exc:
            logger.debug("写入 group_shell 工作区失败: %s", exc)
            return None, None, f"暂无法写入 group_shell 工作区（{type(exc).__name__}），已回退内联数据。"
        finally:
            if writer is not None:
                try:
                    writer.close()
                    await writer.wait_closed()
                except Exception:
                    pass

    @filter.llm_tool(name="lol_metrics_schema")
    async def lol_metrics_schema(
        self,
        event: AstrMessageEvent,
        keyword: str = "",
        entity: str = "",
    ) -> str:
        """查询 Orianna 全部 215 个战绩指标、派生的重伤/破盾与敌我阵营治疗护盾上下文（enemy_*/ally_*/has_anti_heal/has_anti_shield）、3 大实体（match_games/match_items/match_augments）、装备中文名/ID/功能标签、AST 条件公式语法与插件 JSON 示例。制作图表或拉取数据前先查本工具，切勿盲猜字段名。

        Args:
            keyword(string): 可选中文或英文关键词搜索（如 '重伤'、'破盾'、'对手'、'治疗'、'护盾'、'装备'、'眼'、'视野'、'伤害'、'E技能'、'巨蛇'、'凡性'、'enemy'）；留空返回核心字段与总览，填 '*' 返回全部 215 项。
            entity(string): 可选实体过滤：'match_games'（对局、215指标、重伤破盾及敌我阵营统计）、'match_items'（出装明细含 game_id/slot/敌方上下文）、'match_augments'（强化符文含 game_id/slot/敌方上下文）。
        """
        gid, _, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)

        kw = str(keyword or "").strip()
        ent = str(entity or "").strip()
        params: dict[str, Any] = {}
        if kw in {"*", "all", "全部"}:
            params["q"] = "*"
            params["all"] = "true"
        elif kw:
            params["q"] = kw
        if ent:
            params["entity"] = ent

        try:
            data = await self._hub_request("GET", "/api/v1/bot/schema", params=params)
        except Exception as exc:
            return json.dumps({"error": str(exc)}, ensure_ascii=False)

        if isinstance(data, dict):
            if kw and kw not in {"*", "all", "全部"}:
                item_hits = search_items_zh(kw, limit=25)
                if item_hits:
                    data["itemCatalogMatches"] = item_hits
            data["usageHint"] = (
                "画 7 类标准图谱（line/bar/radar/pie/scatter/stat-card/list）请调 lol_craft_plugin（支持 dry_run=True / attach_card=False 静默验证）；"
                "单表/敌我聚合明细拉取请调 lol_query_dataset（最高 2000 行/人，支持 enemy_*/has_anti_heal/has_anti_shield/filters.conditions/CASE WHEN）；"
                "跨对局十人完整阵容与对手治疗/护盾分布深度统计（如近100场海克斯大乱斗重伤破盾排行）请优先调 lol_match_context_dataset。"
            )
        return json.dumps(data, ensure_ascii=False)

    @filter.llm_tool(name="lol_craft_plugin")
    async def lol_craft_plugin(
        self,
        event: AstrMessageEvent,
        plugin_json: str,
        targets: str = "",
        queue_id: int = 0,
        position: str = "",
        champion_id: int = 0,
        attach_card: bool = True,
        dry_run: bool = False,
    ) -> str:
        """闭环编译、安全校验并干跑一个 Orianna 7 类自定义图表插件配置（line/bar/radar/pie/scatter/stat-card/list），支持单人、指定多位群友或全群对比，原生支持 enemy_* 敌方治疗/护盾上下文、has_anti_heal/has_anti_shield、filters.conditions 与 CASE WHEN。校验通过且有数据时，可选渲染并附带高清 Ligne Claire 清线风 PNG 图卡到回复并返回网页交互分享链接。

        Args:
            plugin_json(string): 符合 Orianna PluginConfig 规范的完整 JSON 字符串（包含 manifest, layout, dataQuery, visualization）。务必先用 lol_metrics_schema 查准字段名。
            targets(string): 目标群友：留空默认提问者本人；填 'all'/'全部' 统计本群所有已授权成员（最多12人）；或用逗号分隔多位群友名字/OpenID。
            queue_id(number): 可选全局模式筛选（420单双排/440灵活/450大乱斗/1700斗魂/2400海克斯大乱斗），0 表示不限。
            position(string): 可选全局分路筛选（TOP/JUNGLE/MIDDLE/BOTTOM/UTILITY 或 上单/打野/中单/下路/辅助），留空表示不限。
            champion_id(number): 可选全局英雄数字 ID 筛选（如 157 亚索），0 表示不限。
            attach_card(boolean): 校验通过时是否向群里附带发送清线风 PNG 图卡（默认 true；仅验证或拿数据时传 false 防止发测试图卡刷屏）。
            dry_run(boolean): 静默试跑模式（默认 false；设为 true 时不创建分享链接、不附带图卡，仅返回编译校验与数据预览）。
        """
        gid, gcfg, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)

        try:
            cfg = json.loads(plugin_json) if isinstance(plugin_json, str) else plugin_json
        except json.JSONDecodeError as exc:
            return json.dumps({"valid": False, "errors": [f"JSON 解析错误: {exc}"]}, ensure_ascii=False)
        if not isinstance(cfg, dict):
            return json.dumps({"valid": False, "errors": ["plugin_json 必须是 JSON 对象"]}, ensure_ascii=False)

        openids, all_members, unmatched = await self._resolve_multi_targets(event, gid, targets)
        if str(targets or "").strip() and not all_members and not openids:
            return json.dumps(
                {
                    "valid": False,
                    "errors": [
                        f"本群未找到名为「{'、'.join(unmatched)}」的已授权成员，请确认对方已绑定并开启群内共享。"
                    ],
                },
                ensure_ascii=False,
            )

        global_filters, filter_tags = _build_global_filters(
            queue_id=queue_id, position=position, champion_id=champion_id
        )
        is_dry_run = bool(dry_run)
        want_card = bool(attach_card) and not is_dry_run
        body: dict[str, Any] = {"config": cfg, "createShare": not is_dry_run}
        if all_members:
            body["allMembers"] = True
        elif openids:
            body["qqOpenids"] = openids
            if len(openids) == 1:
                body["qqOpenid"] = openids[0]
        if global_filters:
            body["globalFilters"] = global_filters

        try:
            data = await self._hub_request(
                "POST",
                f"/api/v1/bot/group/{quote(gid)}/craft-plugin",
                json_body=body,
            )
        except Exception as exc:
            return json.dumps({"valid": False, "errors": [str(exc)]}, ensure_ascii=False)

        if not data.get("valid"):
            out_err = {
                "valid": False,
                "errors": data.get("errors") or ["插件配置校验未通过"],
                "resolvedPlayers": data.get("resolvedPlayers") or [],
                "skippedCount": data.get("skippedCount", 0),
                "hint": "请根据 errors 修正字段名、公式或可视化配置（可先用 lol_metrics_schema 查证字段）后重试。",
            }
            if unmatched:
                out_err["unmatchedTargets"] = unmatched
            return json.dumps(out_err, ensure_ascii=False)

        preview_datasets = data.get("previewDatasets") or []
        resolved_players = data.get("resolvedPlayers") or []
        has_rows = any(bool(ds.get("rows")) for ds in preview_datasets if isinstance(ds, dict))

        player_names = [
            str((ds.get("player") or {}).get("gameName") or "").strip()
            for ds in preview_datasets
            if isinstance(ds, dict) and str((ds.get("player") or {}).get("gameName") or "").strip()
        ]
        sub_parts: list[str] = []
        if player_names:
            shown = "、".join(player_names[:5])
            if len(player_names) > 5:
                shown += f" 等 {len(player_names)} 人"
            sub_parts.append(f"采样：{shown}")
        if filter_tags:
            sub_parts.append("筛选：" + " · ".join(filter_tags))
        subtitle = " ｜ ".join(sub_parts)

        attached = False
        if has_rows and want_card:
            card_html = render_custom_plugin_html(
                cfg,
                preview_datasets,
                subtitle=subtitle,
                theme=gcfg["card_theme"],
            )
            attached = await self._queue_card_for_event(event, card_html, width=820)

        # Build compact localized preview for LLM commentary
        compact_datasets = []
        for ds in preview_datasets[:12]:
            if not isinstance(ds, dict):
                continue
            rows = ds.get("rows") or []
            compact_datasets.append(
                {
                    "player": ds.get("player"),
                    "rowCount": len(rows),
                    "previewTruncated": len(rows) > 20,
                    "rows": [enrich_dataset_row(r) for r in rows[:20] if isinstance(r, dict)],
                }
            )

        viz_type = str((cfg.get("visualization") or {}).get("type") or "")
        resp: dict[str, Any] = {
            "valid": True,
            "errors": [],
            "vizType": viz_type,
            "dryRun": is_dry_run,
            "cardAttached": attached,
            "resolvedPlayers": resolved_players,
            "skippedCount": data.get("skippedCount", 0),
            "previewDatasets": compact_datasets,
            "shareUrl": data.get("shareUrl"),
            "hint": (
                "自定义清线风图卡已渲染并将作为独立图片消息发送！请仅输出纯文本/Markdown（严禁图文混排或内联图片）。"
                "请用简体中文做 2-3 句简明锐评，并附上 shareUrl（用户点开可查看网页交互版 ECharts 图表或一键复制插件 JSON 导入桌面端 Orianna）。"
                if attached
                else (
                    "干跑校验通过（dry_run/静默模式，未发图卡）。如需正式发图卡请将 dry_run=False 且 attach_card=True 重调；如需拉取全量明细行请用 lol_query_dataset。"
                    if (is_dry_run or not want_card)
                    else (
                        "配置校验通过，但当前筛选条件下未匹配到有效对局记录（暂无图卡可附带）。可告知群友或放宽筛选条件重试。"
                        if not has_rows
                        else "配置校验通过并生成交互分享链接，请用简体中文总结数据并附上 shareUrl。"
                    )
                )
            ),
        }
        if unmatched:
            resp["unmatchedTargets"] = unmatched
        return json.dumps(resp, ensure_ascii=False)

    @filter.llm_tool(name="lol_query_dataset")
    async def lol_query_dataset(
        self,
        event: AstrMessageEvent,
        query_json: str,
        targets: str = "",
        queue_id: int = 0,
        position: str = "",
        champion_id: int = 0,
        max_rows_per_player: int = 200,
        save_for_shell: bool = True,
    ) -> str:
        """通过安全只读 AST 编译器静默查询本群已授权成员的英雄联盟结构化数据集（支持 215 项指标、enemy_*/ally_* 同局敌我治疗护盾聚合、has_anti_heal/has_anti_shield、filters.conditions、CASE WHEN、COUNT(DISTINCT ...)，并自动补充中文英雄/模式/分路/装备/符文名与反制装备标签），可选直接写入 group_shell 共享工作区 /workspace/*.json 供 Python 分析绘图。

        Args:
            query_json(string): 符合 Orianna PluginDataQuery 规范的 JSON 字符串（包含 entity, filters, groupBy, metrics, sortBy, outputLimit；可先用 lol_metrics_schema 查字段）。
            targets(string): 目标群友：留空默认提问者本人；填 'all'/'全部' 查询本群所有已授权成员（最多12人）；或逗号分隔多位群友名字/OpenID。
            queue_id(number): 可选全局模式筛选（420单双排/440灵活/450大乱斗/2400海克斯大乱斗/1700斗魂；0 为不限）。
            position(string): 可选全局分路筛选（如 TOP/MIDDLE 或 上单/中单，留空不限）。
            champion_id(number): 可选全局英雄 ID 筛选（0 为不限）。
            max_rows_per_player(number): 每位玩家最多返回行数（默认 200，范围 1~2000；查 match_items 100场展开建议设 700~1000）。
            save_for_shell(boolean): 是否自动将数据写入 group_shell 的 /workspace 供 Python 读取（默认 true）。
        """
        gid, _, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)

        try:
            q_obj = json.loads(query_json) if isinstance(query_json, str) else query_json
        except json.JSONDecodeError as exc:
            return json.dumps({"error": f"query_json 解析错误: {exc}"}, ensure_ascii=False)
        if isinstance(q_obj, dict) and isinstance(q_obj.get("dataQuery"), dict) and "metrics" not in q_obj:
            q_obj = q_obj["dataQuery"]
        if not isinstance(q_obj, dict):
            return json.dumps({"error": "query_json 必须是符合 PluginDataQuery 的 JSON 对象"}, ensure_ascii=False)

        openids, all_members, unmatched = await self._resolve_multi_targets(event, gid, targets)
        if str(targets or "").strip() and not all_members and not openids:
            return json.dumps(
                {
                    "status": "empty",
                    "error": f"本群未找到名为「{'、'.join(unmatched)}」的已授权成员。",
                },
                ensure_ascii=False,
            )

        global_filters, filter_tags = _build_global_filters(
            queue_id=queue_id, position=position, champion_id=champion_id
        )
        try:
            max_rows = max(1, min(2000, int(float(max_rows_per_player or 200))))
        except (TypeError, ValueError):
            max_rows = 200

        body: dict[str, Any] = {"query": q_obj, "maxRowsPerPlayer": max_rows}
        if all_members:
            body["allMembers"] = True
        elif openids:
            body["qqOpenids"] = openids
        if global_filters:
            body["globalFilters"] = global_filters

        try:
            data = await self._hub_request(
                "POST",
                f"/api/v1/bot/group/{quote(gid)}/query",
                json_body=body,
            )
        except Exception as exc:
            return json.dumps({"error": str(exc)}, ensure_ascii=False)

        if data.get("status") != "available":
            if unmatched and isinstance(data, dict):
                data["unmatchedTargets"] = unmatched
            return json.dumps(data, ensure_ascii=False)

        enriched_datasets: list[dict[str, Any]] = []
        flat_records: list[dict[str, Any]] = []
        col_order: list[str] = []
        col_seen: set[str] = set()

        for ds in data.get("datasets") or []:
            if not isinstance(ds, dict):
                continue
            player = ds.get("player") or {}
            pname = str(player.get("gameName") or "群友")
            ppuuid = str(player.get("puuid") or "")
            e_rows: list[dict[str, Any]] = []
            for r in ds.get("rows") or []:
                if not isinstance(r, dict):
                    continue
                er = enrich_dataset_row(r)
                e_rows.append(er)
                rec = {"player_name": pname, "puuid": ppuuid, **er}
                flat_records.append(rec)
                for k in er.keys():
                    if k not in col_seen:
                        col_seen.add(k)
                        col_order.append(k)
            ds_item: dict[str, Any] = {
                "player": player,
                "rowCount": len(e_rows),
                "rows": e_rows,
            }
            if "totalRowsBeforeCap" in ds:
                ds_item["totalRowsBeforeCap"] = ds["totalRowsBeforeCap"]
            if "truncated" in ds:
                ds_item["truncated"] = bool(ds["truncated"])
            enriched_datasets.append(ds_item)

        full_payload = {
            "meta": {
                "groupId": gid,
                "filters": global_filters,
                "filterTags": filter_tags,
                "totalRows": len(flat_records),
                "maxRowsPerPlayer": data.get("maxRowsPerPlayer", max_rows),
                "anyTruncated": bool(data.get("anyTruncated", False)),
                "columns": col_order,
                "generatedAt": datetime.now(_SHANGHAI).isoformat(),
            },
            "resolvedPlayers": data.get("resolvedPlayers") or [],
            "skippedCount": data.get("skippedCount", 0),
            "datasets": enriched_datasets,
            "records": flat_records,
        }

        ws_path: str | None = None
        ws_fname: str | None = None
        shell_note: str | None = None
        if bool(save_for_shell):
            ws_path, ws_fname, shell_note = await self._stage_dataset_for_group_shell(
                event, full_payload
            )

        resp: dict[str, Any] = {
            "status": "available",
            "totalRows": len(flat_records),
            "anyTruncated": bool(data.get("anyTruncated", False)),
            "columns": col_order,
            "resolvedPlayers": data.get("resolvedPlayers") or [],
            "skippedCount": data.get("skippedCount", 0),
            "shellReady": bool(ws_path),
        }
        if unmatched:
            resp["unmatchedTargets"] = unmatched

        serialized_ds = json.dumps(enriched_datasets, ensure_ascii=False)
        if ws_path:
            resp["shellWorkspacePath"] = ws_path
            resp["shellFileName"] = ws_fname
            resp["sampleRows"] = flat_records[:5]
            if len(serialized_ds) <= 12000:
                resp["datasets"] = enriched_datasets
            resp["hint"] = (
                f"数据集已写入 group_shell 共享工作区 {ws_path}（共 {len(flat_records)} 行，已附带 *_zh 中文字段）。"
                f"请在 group_shell 中直接用 Python 读取：data = json.load(open('{ws_path}', encoding='utf-8'))，"
                "扁平行表在 data['records']（含 player_name），按玩家分组在 data['datasets']；画图请设置中文字体 Noto Sans CJK SC 并通过 output_file 导出。"
            )
        else:
            if shell_note:
                resp["shellNote"] = shell_note
            if len(serialized_ds) <= 32000:
                resp["datasets"] = enriched_datasets
            else:
                cap_per = max(5, min(30, 120 // max(1, len(enriched_datasets))))
                resp["datasets"] = [
                    {
                        "player": ds["player"],
                        "totalRows": len(ds["rows"]),
                        "rows": ds["rows"][:cap_per],
                        "truncated": len(ds["rows"]) > cap_per,
                    }
                    for ds in enriched_datasets
                ]
            resp["hint"] = "已返回中文化结构化数据集，可直接分析总结或交由 group_shell 做进一步统计绘图。"

        return json.dumps(resp, ensure_ascii=False)

    @filter.llm_tool(name="lol_match_context_dataset")
    async def lol_match_context_dataset(
        self,
        event: AstrMessageEvent,
        targets: str = "all",
        scope: str = "group_recent",
        queue_id: int = 0,
        queue_ids: str = "",
        limit: int = 100,
        include_participants: bool = True,
        save_for_shell: bool = True,
    ) -> str:
        """【跨对局十人上下文静默批量统计工具】一次性拉取本群或指定群友最近 N 场对局（最多 300 场）的完整敌我阵营数据（含十人匿名化阵容、出装、治疗/护盾/有效治疗护盾/自我缓和伤害、海克斯强化、重伤/破盾标记），绝不发测试图卡。内置直接返回「敌方治疗/护盾分布与重伤/破盾排行榜汇总」，同时自动写入 group_shell `/workspace/*.json` 供 Python 自定义阈值、分英雄统计或出图。

        Args:
            targets(string): 目标群友：默认 'all'（全群所有已授权成员）；也可留空表示提问者本人，或逗号分隔多位群友名字/OpenID。
            scope(string): 采样口径：'group_recent'（本群最近 limit 场去重对局，默认，适合「最近100场海克斯大乱斗」群车队排行）或 'per_player_recent'（每位目标成员各自最近 limit 场的并集）。
            queue_id(number): 可选单一队列筛选（420单双排/440灵活/450极地大乱斗/2400海克斯大乱斗/1700斗魂），0 表示不限。
            queue_ids(string): 可选逗号分隔的多队列筛选（如 '2400,2410,2450' 覆盖全部海克斯大乱斗变体），留空不限。
            limit(number): 采样最近场次数量（默认 100，范围 1~300）。
            include_participants(boolean): 是否在写入工作区的数据中包含每局完整十人匿名化明细（默认 true；未授权路人已脱敏为 路人（英雄名））。
            save_for_shell(boolean): 是否自动将完整数据集写入 group_shell `/workspace/*.json` 供 Python 深度分析与自定义绘图（默认 true）。
        """
        gid, _, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)

        openids, all_members, unmatched = await self._resolve_multi_targets(
            event, gid, targets or "all"
        )
        if str(targets or "").strip() and not all_members and not openids:
            return json.dumps(
                {
                    "status": "empty",
                    "error": f"本群未找到名为「{'、'.join(unmatched)}」的已授权成员。",
                },
                ensure_ascii=False,
            )

        qids_list: list[int] = []
        try:
            q_single = int(float(queue_id or 0))
            if q_single > 0:
                qids_list.append(q_single)
        except (TypeError, ValueError):
            pass
        for tok in re.split(r"[,，、\s]+", str(queue_ids or "").strip()):
            if not tok:
                continue
            try:
                v = int(float(tok))
                if v > 0 and v not in qids_list:
                    qids_list.append(v)
            except (TypeError, ValueError):
                continue

        try:
            lim = max(1, min(300, int(float(limit or 100))))
        except (TypeError, ValueError):
            lim = 100

        norm_scope = (
            "per_player_recent"
            if str(scope or "").strip().lower() in {"per_player_recent", "per_player"}
            else "group_recent"
        )
        body: dict[str, Any] = {
            "scope": norm_scope,
            "limit": lim,
            "includeParticipants": bool(include_participants),
        }
        if all_members:
            body["allMembers"] = True
        elif openids:
            body["qqOpenids"] = openids
        if qids_list:
            body["queueIds"] = qids_list

        try:
            data = await self._hub_request(
                "POST",
                f"/api/v1/bot/group/{quote(gid)}/matches-context",
                json_body=body,
            )
        except Exception as exc:
            return json.dumps({"error": str(exc)}, ensure_ascii=False)

        if data.get("status") != "available":
            if unmatched and isinstance(data, dict):
                data["unmatchedTargets"] = unmatched
            return json.dumps(data, ensure_ascii=False)

        raw_matches = data.get("matches") or []
        enriched_matches, flat_member_rows, summary = _localize_and_summarize_matches_context(
            raw_matches
        )

        full_payload = {
            "meta": {
                "groupId": gid,
                "scope": data.get("scope", norm_scope),
                "queueIds": qids_list,
                "limit": lim,
                "matchCount": len(enriched_matches),
                "fullRosterMatchCount": int(data.get("fullRosterMatchCount") or 0),
                "memberRowCount": len(flat_member_rows),
                "generatedAt": datetime.now(_SHANGHAI).isoformat(),
            },
            "resolvedPlayers": data.get("resolvedPlayers") or [],
            "skippedCount": data.get("skippedCount", 0),
            "summary": summary,
            "memberRows": flat_member_rows,
            "matches": enriched_matches,
        }

        ws_path: str | None = None
        ws_fname: str | None = None
        shell_note: str | None = None
        if bool(save_for_shell):
            ws_path, ws_fname, shell_note = await self._stage_dataset_for_group_shell(
                event, full_payload
            )

        resp: dict[str, Any] = {
            "status": "available",
            "scope": data.get("scope", norm_scope),
            "matchCount": len(enriched_matches),
            "fullRosterMatchCount": int(data.get("fullRosterMatchCount") or 0),
            "memberRowCount": len(flat_member_rows),
            "resolvedPlayers": data.get("resolvedPlayers") or [],
            "skippedCount": data.get("skippedCount", 0),
            "summary": summary,
            "shellReady": bool(ws_path),
        }
        if unmatched:
            resp["unmatchedTargets"] = unmatched
        if ws_path:
            resp["shellWorkspacePath"] = ws_path
            resp["shellFileName"] = ws_fname
            resp["hint"] = (
                f"已静默拉取 {len(enriched_matches)} 场对局（其中 {resp['fullRosterMatchCount']} 场含完整敌我阵营数据），"
                f"summary.antiHealShieldLeaderboard 已直接算出基于本样本 P75 阈值的重伤/破盾排行榜；"
                f"完整十人匿名化明细与扁平行表已写入 {ws_path}（data['memberRows'] 与 data['matches']），"
                "如需按自定义阈值、特定高回复/高护盾英雄阵容、成装 vs 散件拆分统计或绘制高阶图表，可直接在 group_shell 中用 Python 分析。"
            )
        else:
            if shell_note:
                resp["shellNote"] = shell_note
            resp["sampleMemberRows"] = flat_member_rows[:12]
            resp["hint"] = (
                f"已静默拉取 {len(enriched_matches)} 场对局并直接返回 summary.antiHealShieldLeaderboard 与敌方治疗/护盾分布。"
            )

        return json.dumps(resp, ensure_ascii=False)

    @filter.llm_tool(name="lol_live_status")
    async def lol_live_status(self, event: AstrMessageEvent) -> str:
        """查看当前本群有哪些已授权成员正在进行英雄联盟对局（由桌面端实时心跳上报），有人在对局时附带清线风实时战况图卡。"""
        gid, gcfg, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)
        try:
            data = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/live")
        except Exception as exc:
            return json.dumps({"error": str(exc)}, ensure_ascii=False)

        active = data.get("active") or []
        localized_active = []
        for a in active:
            cz, ctitle, _ = champion_info(a.get("championId"), a.get("championName"))
            item = dict(a)
            item["championName"] = cz
            item["championTitle"] = ctitle
            item["queueName"] = queue_zh(a.get("queueId"), a.get("gameMode"))
            item["elapsedText"] = fmt_elapsed_zh(a.get("gameTimeSec", 0))
            item["stateText"] = live_state_zh(a.get("state"))
            localized_active.append(item)

        attached = False
        if active:
            card_html = render_live_status_html(data, theme=gcfg["card_theme"])
            attached = await self._queue_card_for_event(event, card_html, width=760)

        return json.dumps(
            {
                "active": localized_active,
                "cardAttached": attached,
                "hint": "请使用简体中文播报实时战况（英雄名与模式名一律使用中文）。",
            },
            ensure_ascii=False,
        )

    @filter.llm_tool(name="lol_bind_account")
    async def lol_bind_account(
        self,
        event: AstrMessageEvent,
        riot_id: str,
        puuid: str = "",
    ) -> str:
        """帮助发言人将本人的 QQ 账号与英雄联盟 Riot ID（如 春秋蝉#23760）在本群完成绑定并默认开启本群战绩共享。若超级管理员需要为其他群友代为绑定，请调用 lol_admin_bind_account。

        Args:
            riot_id(string): 玩家的 Riot ID，格式为 游戏名#标签（如 春秋蝉#23760），也支持仅填已入库的游戏名。
            puuid(string): 可选精确 PUUID（通常留空，由 Hub 自动从已入库战绩中匹配）。
        """
        gid, _, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)
        try:
            data = await self._bind_with_hub(
                group_id=gid,
                qq_openid=_get_sender_id(event),
                riot_id=riot_id,
                puuid=puuid,
                share_to_group=True,
            )
            return json.dumps(data, ensure_ascii=False)
        except Exception as exc:
            return json.dumps({"error": str(exc)}, ensure_ascii=False)

    @filter.llm_tool(name="lol_admin_bind_account")
    async def lol_admin_bind_account(
        self,
        event: AstrMessageEvent,
        target_member: str,
        riot_id: str,
        puuid: str = "",
        share_to_group: bool = True,
    ) -> str:
        """【仅超级管理员可用】主动为本群其他群友代为绑定（或改绑）英雄联盟 Riot ID，并默认开启本群战绩共享，适合替懒得手动绑定的群友一键入库。

        Args:
            target_member(string): 目标群友的 QQ OpenID、群昵称、别名或 @提及标记；若当前消息仅 @ 了一位群友也可留空自动识别。
            riot_id(string): 目标群友的英雄联盟 Riot ID，格式为 游戏名#标签（如 RNGFaker#27202、后 来#10187、给心心养小狗#22773），也可仅填已入库的游戏名由云端自动匹配。
            puuid(string): 可选精确 PUUID（通常留空）。
            share_to_group(boolean): 绑定后是否开启该成员的本群战绩共享，默认 true。
        """
        gid, _, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)
        if not self._is_superuser(event):
            return json.dumps(
                {"error": "权限不足：仅超级管理员可以为其他群友代为绑定英雄联盟账号。普通成员请绑定本人账号。"},
                ensure_ascii=False,
            )

        target_openid, target_name, resolve_err, known_members = self._resolve_group_member_for_admin(
            event, gid, target_member
        )
        if resolve_err or not target_openid:
            return json.dumps(
                {
                    "error": resolve_err or "无法识别目标群友。",
                    "knownGroupMembers": known_members,
                    "hint": "请结合群聊上下文核对 knownGroupMembers 中的对应群友，或请超级管理员 @该群友后重试。",
                },
                ensure_ascii=False,
            )

        try:
            data = await self._bind_with_hub(
                group_id=gid,
                qq_openid=target_openid,
                riot_id=riot_id,
                puuid=puuid,
                share_to_group=bool(share_to_group),
            )
            data["targetMember"] = target_name
            data["targetOpenid"] = target_openid
            data["hint"] = "代绑成功，请使用简体中文向超级管理员确认目标群友与绑定的完整 游戏名#标签。"
            return json.dumps(data, ensure_ascii=False)
        except Exception as exc:
            return json.dumps(
                {
                    "error": str(exc),
                    "targetMember": target_name,
                    "targetOpenid": target_openid,
                },
                ensure_ascii=False,
            )

    @filter.llm_tool(name="lol_admin_unbind_account")
    async def lol_admin_unbind_account(
        self,
        event: AstrMessageEvent,
        target_member: str,
        action: str = "unbind",
    ) -> str:
        """【仅超级管理员可用】为本群其他群友解除英雄联盟账号绑定或调整其本群战绩共享开关。

        Args:
            target_member(string): 目标群友的 QQ OpenID、群昵称、别名或 @提及标记。
            action(string): 'unbind'/'解绑' 解除绑定，'off'/'关闭' 关闭本群共享，'on'/'开启' 开启本群共享（默认 unbind）。
        """
        gid, _, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)
        if not self._is_superuser(event):
            return json.dumps(
                {"error": "权限不足：仅超级管理员可以管理其他群友的英雄联盟绑定状态。"},
                ensure_ascii=False,
            )

        target_openid, target_name, resolve_err, known_members = self._resolve_group_member_for_admin(
            event, gid, target_member
        )
        if resolve_err or not target_openid:
            return json.dumps(
                {
                    "error": resolve_err or "无法识别目标群友。",
                    "knownGroupMembers": known_members,
                },
                ensure_ascii=False,
            )

        act = _PRIVACY_ALIASES.get((action or "unbind").strip().lower(), "unbind")
        try:
            data = await self._hub_request(
                "POST",
                "/api/v1/bot/privacy",
                json_body={
                    "groupId": gid,
                    "qqOpenid": target_openid,
                    "shareToGroup": act == "on",
                    "unbind": act == "unbind",
                },
            )
            data["targetMember"] = target_name
            data["targetOpenid"] = target_openid
            data["action"] = act
            return json.dumps(data, ensure_ascii=False)
        except Exception as exc:
            return json.dumps({"error": str(exc)}, ensure_ascii=False)

    @filter.llm_tool(name="lol_privacy_toggle")
    async def lol_privacy_toggle(
        self,
        event: AstrMessageEvent,
        action: str = "off",
    ) -> str:
        """切换发言人在本群的英雄联盟战绩共享隐私开关或解绑账号。

        Args:
            action(string): 'on'/'开启' 开启本群共享，'off'/'关闭' 关闭本群共享，'unbind'/'解绑' 彻底解绑本群记录。
        """
        gid, _, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)
        act = _PRIVACY_ALIASES.get((action or "off").strip().lower(), "off")
        body = {
            "groupId": gid,
            "qqOpenid": _get_sender_id(event),
            "shareToGroup": act == "on",
            "unbind": act == "unbind",
        }
        try:
            data = await self._hub_request("POST", "/api/v1/bot/privacy", json_body=body)
            return json.dumps(data, ensure_ascii=False)
        except Exception as exc:
            return json.dumps({"error": str(exc)}, ensure_ascii=False)

    # ------------------------------------------------------------------
    # Direct slash command `/lol` (also `/英雄联盟`)
    # ------------------------------------------------------------------

    @filter.command("lol", alias={"英雄联盟"}, priority=12)
    @filter.custom_filter(OriannaGroupGuard, False)
    async def cmd_lol(self, event: AstrMessageEvent):
        """英雄联盟战绩指令：/lol [战绩|复盘|羁绊|对比|周报|实时|绑定|隐私|成员|帮助]"""
        try:
            await self._handle_lol_command(event)
        except Exception as exc:
            logger.exception("执行 /lol 指令异常: %s", exc)
            await self._send_command_reply(event, f"执行失败：{exc}")
        finally:
            event.stop_event()

    @filter.command("lol代绑", priority=12)
    @filter.custom_filter(OriannaSuperuserGuard, False)
    async def cmd_lol_admin_bind(self, event: AstrMessageEvent):
        """【超管专属】为本群其他群友代为绑定英雄联盟账号：/lol代绑 <@群友|群昵称|OpenID> <游戏名#标签>"""
        try:
            gid, _, err = self._check_event_enabled(event)
            if err or not gid:
                await self._send_command_reply(event, err or "当前不可用。")
                return
            if not self._is_superuser(event):
                await self._send_command_reply(event, "权限不足：仅超级管理员可以为他人代为绑定英雄联盟账号。")
                return
            raw = str(getattr(event, "get_message_str", lambda: "")() or getattr(event, "message_str", "") or "")
            mentioned = _extract_mentions(event, raw)
            cleaned = _MENTION_TAG_RE.sub(" ", raw).strip()
            cleaned = re.sub(r"^(?:小乐\s*)?[/／]?", "", cleaned).strip()
            parts = cleaned.split(maxsplit=1)
            arg = parts[1].strip() if len(parts) == 2 else ""
            await self._execute_admin_bind_cmd(event, gid, arg, mentioned)
        except Exception as exc:
            logger.exception("执行 /lol代绑 指令异常: %s", exc)
            await self._send_command_reply(event, f"代绑失败：{exc}")
        finally:
            event.stop_event()

    async def _execute_admin_bind_cmd(
        self,
        event: AstrMessageEvent,
        gid: str,
        arg: str,
        mentioned: list[str],
    ) -> None:
        if not self._is_superuser(event):
            await self._send_command_reply(event, "权限不足：仅超级管理员可以为他人代为绑定英雄联盟账号。")
            return
        target_str, riot_id = _parse_admin_bind_arg(arg, mentioned)
        if not riot_id:
            await self._send_command_reply(
                event,
                "用法：/lol 代绑 <@群友|群昵称|OpenID> <游戏名#标签或游戏名>\n"
                "示例：/lol 代绑 @江雪 RNGFaker#27202 或 /lol代绑 江雪 后 来#10187",
            )
            return
        target_openid, target_name, resolve_err, _ = self._resolve_group_member_for_admin(
            event, gid, target_str, mentioned=mentioned
        )
        if resolve_err or not target_openid:
            await self._send_command_reply(event, resolve_err or "无法识别目标群友。")
            return
        try:
            res = await self._bind_with_hub(
                group_id=gid,
                qq_openid=target_openid,
                riot_id=riot_id,
                share_to_group=True,
            )
            b = res.get("binding") or {}
            tag_str = f"#{b.get('tagLine')}" if b.get("tagLine") else ""
            await self._send_command_reply(
                event,
                f"已为群友「{target_name}」代为绑定：{b.get('gameName')}{tag_str}（已默认开启本群战绩共享，对方随时可发送 /lol 隐私 关闭）。",
            )
        except Exception as exc:
            await self._send_command_reply(event, f"为「{target_name}」代绑失败：{exc}")

    async def _handle_lol_command(self, event: AstrMessageEvent) -> None:
        gid, gcfg, err = self._check_event_enabled(event)
        if err or not gid:
            await self._send_command_reply(event, err or "当前不可用。")
            return

        sub, arg, mentioned = _extract_command_args(event)
        theme = gcfg["card_theme"]

        if sub == "help":
            help_text = (
                "【英雄联盟战绩指令一览】\n"
                "/lol 战绩 [玩家名/@群友] — 查看近期战绩图卡（兼容 recent）\n"
                "/lol 复盘 [玩家名/@群友] — 查看最近一局十人复盘图卡（兼容 match）\n"
                "/lol 时间线 [玩家名/@群友] — 查看最近一局经济拐点与资源团节奏（兼容 timeline）\n"
                "/lol 羁绊 [玩家名/@群友] — 查看本群开黑羁绊榜（兼容 synergy）\n"
                "/lol 对比 [玩家1 玩家2...] — 查看多维战力雷达对比（兼容 compare）\n"
                "/lol 周报 — 查看本群近 7 日战绩周报（兼容 weekly）\n"
                "/lol 实时 — 查看正在对局中的群友（兼容 live）\n"
                "/lol 绑定 <游戏名#标签> — 认领并绑定本人账号（兼容 bind）\n"
                "/lol 隐私 <开启|关闭|解绑> — 控制本群战绩共享权限（兼容 privacy）\n"
                "/lol 成员 — 查看本群已授权成员列表（兼容 members）\n"
            )
            if self._is_superuser(event):
                help_text += (
                    "\n【超级管理员专属】\n"
                    "/lol 代绑 <@群友|群昵称|OpenID> <游戏名#标签> — 为他人代为绑定（同 /lol代绑）\n"
                    "/lol 代解绑 <@群友|群昵称|OpenID> — 为他人解除本群绑定\n"
                )
            help_text += (
                "提示：也可以直接 @小乐 用自然语言查战绩、复盘对局、对比队友、定制 7 类清线数据图谱"
                "（折线/柱状/雷达/环形/散点/看板/排行）或做高级 Python 统计分析。"
            )
            await self._send_command_reply(event, help_text)
            return

        if sub == "admin_bind":
            await self._execute_admin_bind_cmd(event, gid, arg, mentioned)
            return

        if sub == "admin_unbind":
            if not self._is_superuser(event):
                await self._send_command_reply(event, "权限不足：仅超级管理员可以为他人解除绑定。")
                return
            target_openid, target_name, resolve_err, _ = self._resolve_group_member_for_admin(
                event, gid, arg, mentioned=mentioned
            )
            if resolve_err or not target_openid:
                await self._send_command_reply(event, resolve_err or "用法：/lol 代解绑 <@群友|群昵称|OpenID>")
                return
            try:
                await self._hub_request(
                    "POST",
                    "/api/v1/bot/privacy",
                    json_body={
                        "groupId": gid,
                        "qqOpenid": target_openid,
                        "shareToGroup": False,
                        "unbind": True,
                    },
                )
                await self._send_command_reply(event, f"已为群友「{target_name}」解除本群英雄联盟账号绑定。")
            except Exception as exc:
                await self._send_command_reply(event, f"为「{target_name}」代解绑失败：{exc}")
            return

        if sub == "bind":
            if not arg:
                await self._send_command_reply(event, "用法：/lol 绑定 玩家名#标签（例如 /lol 绑定 春秋蝉#23760）")
                return
            try:
                res = await self._bind_with_hub(
                    group_id=gid,
                    qq_openid=_get_sender_id(event),
                    riot_id=arg,
                    share_to_group=True,
                )
                b = res.get("binding") or {}
                tag_str = f"#{b.get('tagLine')}" if b.get("tagLine") else ""
                await self._send_command_reply(
                    event,
                    f"绑定成功：{b.get('gameName')}{tag_str}（已开启本群战绩共享，随时可发送 /lol 隐私 关闭）。",
                )
            except Exception as exc:
                await self._send_command_reply(event, f"绑定失败：{exc}")
            return

        if sub == "privacy":
            act = _PRIVACY_ALIASES.get(arg.lower() if arg else "off")
            if not act:
                await self._send_command_reply(event, "用法：/lol 隐私 开启 | 关闭 | 解绑（兼容 on | off | unbind）")
                return
            try:
                await self._hub_request(
                    "POST",
                    "/api/v1/bot/privacy",
                    json_body={
                        "groupId": gid,
                        "qqOpenid": _get_sender_id(event),
                        "shareToGroup": act == "on",
                        "unbind": act == "unbind",
                    },
                )
                tips = {
                    "on": "已开启本群战绩共享。",
                    "off": "已关闭本群战绩共享，他人将无法通过机器人查看你的战绩。",
                    "unbind": "已解除你在本群的英雄联盟账号绑定。",
                }
                await self._send_command_reply(event, tips[act])
            except Exception as exc:
                await self._send_command_reply(event, f"设置失败：{exc}")
            return

        if sub == "recent":
            qq_openid, puuid, matched = await self._resolve_target_openid(event, gid, arg, mentioned=mentioned)
            if arg and not matched:
                await self._send_command_reply(event, f"本群未找到名为「{arg}」的已绑定成员，请先发送 /lol 成员 查看名单。")
                return
            params: dict[str, Any] = {"count": 10, "createShare": "true"}
            if puuid:
                params["puuid"] = puuid
            else:
                params["qqOpenid"] = qq_openid or _get_sender_id(event)
            try:
                data = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/recent", params=params)
                if data.get("status") != "available":
                    await self._send_command_reply(event, str(data.get("detail") or "暂无权限或尚未绑定账号，请发送 /lol 绑定 游戏名#标签。"))
                    return
                self._enrich_player_nickname(gid, data.get("player"), event=event)
                if _plugin_bridge is not None:
                    _plugin_bridge.attach_structured_output(
                        event,
                        "lol_recent",
                        {
                            "player": data.get("player", {}).get("gameName"),
                            "summary": data.get("summary"),
                            "matches": [_localize_match_summary_item(m) for m in (data.get("matches") or [])[:10]],
                            "latestMatchShareUrl": data.get("latestMatchShareUrl"),
                        },
                    )
                s = data.get("summary") or {}
                url = data.get("latestMatchShareUrl")
                msg = (
                    f"{data.get('player', {}).get('gameName')} 近 {s.get('sampleSize', 0)} 场："
                    f"{s.get('wins', 0)}胜{s.get('losses', 0)}负（胜率 {round(float(s.get('winRate', 0)) * 100, 1):.1f}%），"
                    f"场均 KDA {float(s.get('avgKda', 0)):.2f}，场均伤害 {fmt_num_zh(s.get('avgDamage', 0))}。"
                )
                if url:
                    msg += f"\n最新一局十人详情：{url}"
                await self._send_command_reply(
                    event,
                    msg,
                    html_doc=render_recent_matches_html(data, theme=theme),
                    width=780,
                )
            except Exception as exc:
                await self._send_command_reply(event, f"查询战绩失败：{exc}")
            return

        if sub == "match":
            qq_openid, puuid, matched = await self._resolve_target_openid(event, gid, arg, mentioned=mentioned)
            if arg and not matched:
                await self._send_command_reply(event, f"本群未找到名为「{arg}」的已绑定成员。")
                return
            qparams: dict[str, Any] = {"count": 1, "createShare": "false"}
            if puuid:
                qparams["puuid"] = puuid
            else:
                qparams["qqOpenid"] = qq_openid or _get_sender_id(event)
            try:
                rec = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/recent", params=qparams)
                if rec.get("status") != "available":
                    await self._send_command_reply(event, str(rec.get("detail") or "暂无权限或尚未绑定账号。"))
                    return
                first = (rec.get("matches") or [None])[0]
                if not first:
                    await self._send_command_reply(event, "暂未找到该成员的近期对局记录。")
                    return
                pid = str(first.get("platform_id") or "")
                gm_id = int(first.get("game_id") or 0)
                data = await self._hub_request(
                    "GET", f"/api/v1/bot/group/{quote(gid)}/match/{quote(pid)}/{gm_id}"
                )
                if _plugin_bridge is not None:
                    _plugin_bridge.attach_structured_output(
                        event, "lol_match_review", _localize_match_review_for_llm(data)
                    )
                info = (data.get("detail") or {}).get("match_info") or {}
                qlabel = queue_zh(info.get("queue_id"), info.get("game_mode"))
                dur = fmt_duration_zh(info.get("game_duration", 0))
                url = data.get("shareUrl")
                msg = f"【十人复盘】{qlabel} · 时长 {dur}。"
                if url:
                    msg += f"\n交互战报与时间线：{url}"
                await self._send_command_reply(
                    event,
                    msg,
                    html_doc=render_match_review_html(data, theme=theme),
                    width=840,
                )
            except Exception as exc:
                await self._send_command_reply(event, f"查询对局复盘失败：{exc}")
            return

        if sub == "timeline":
            qq_openid, puuid, matched = await self._resolve_target_openid(event, gid, arg, mentioned=mentioned)
            if arg and not matched:
                await self._send_command_reply(event, f"本群未找到名为「{arg}」的已绑定成员。")
                return
            qparams: dict[str, Any] = {"count": 5, "createShare": "false"}
            if puuid:
                qparams["puuid"] = puuid
            else:
                qparams["qqOpenid"] = qq_openid or _get_sender_id(event)
            try:
                rec = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/recent", params=qparams)
                if rec.get("status") != "available":
                    await self._send_command_reply(event, str(rec.get("detail") or "暂无权限或尚未绑定账号。"))
                    return
                matches = rec.get("matches") or []
                chosen = next((m for m in matches if m.get("hasTimeline")), matches[0] if matches else None)
                if not chosen:
                    await self._send_command_reply(event, "暂未找到该成员的近期对局记录。")
                    return
                pid = str(chosen.get("platform_id") or "")
                gm_id = int(chosen.get("game_id") or 0)
                ov_res = await self._hub_request(
                    "GET",
                    f"/api/v1/bot/group/{quote(gid)}/match/{quote(pid)}/{gm_id}/timeline/overview",
                )
                if ov_res.get("status") != "available":
                    await self._send_command_reply(event, str(ov_res.get("detail") or "该对局暂无时间线数据。"))
                    return
                ov = format_overview_slice(ov_res.get("data") or {}, ov_res.get("matchInfo"))
                if _plugin_bridge is not None:
                    _plugin_bridge.attach_structured_output(event, "lol_timeline_overview", ov)
                m_hdr = ov.get("match") or {}
                peaks = ov.get("goldPeaks") or {}
                lines = [
                    f"【时间线节奏总览】{m_hdr.get('queue', '对局')} #{gm_id} · 时长 {m_hdr.get('duration', ov.get('duration', ''))}",
                    f"经济峰值：蓝方最大领先 {peaks.get('maxBlueLead', '-')}｜红方最大领先 {peaks.get('maxRedLead', '-')}",
                ]
                fb = ov.get("firstBlood")
                if fb:
                    lines.append(
                        f"一血：{fb.get('time')} {fb.get('killer')} 击杀 {fb.get('victim')}"
                        + ("（单杀）" if fb.get("solo") else "")
                        + (f" @{fb.get('zone')}" if fb.get("zone") else "")
                    )
                if ov.get("laningHeadline"):
                    lines.append(f"对线期：{ov['laningHeadline']}")
                tps = ov.get("turningPointsTop3") or []
                if tps:
                    lines.append("经济拐点 Top 3：")
                    for tp in tps:
                        lines.append(f"  {tp.get('rank')}. {tp.get('summary')}")
                objs = ov.get("objectiveFights") or []
                if objs:
                    lines.append(f"资源团节点（共 {len(objs)} 场）：")
                    for ob in objs[:6]:
                        tag = "爆发团战" if ob.get("contested") else "无伤控图"
                        lines.append(
                            f"  #{ob.get('id')} {ob.get('time')} {ob.get('objective')} → {ob.get('winner')}（{ob.get('kills')}，{tag}）"
                        )
                lines.append("提示：直接 @小乐 追问「复盘这把小龙团/对线期/我为什么老死」，将按需调取专项低 token 切片。")
                await self._send_command_reply(event, "\n".join(lines))
            except Exception as exc:
                await self._send_command_reply(event, f"查询时间线失败：{exc}")
            return

        if sub == "synergy":
            qq_openid, _, matched = await self._resolve_target_openid(event, gid, arg, mentioned=mentioned)
            if arg and not matched:
                await self._send_command_reply(event, f"本群未找到名为「{arg}」的已绑定成员。")
                return
            try:
                data = await self._hub_request(
                    "GET",
                    f"/api/v1/bot/group/{quote(gid)}/synergy",
                    params={"qqOpenid": qq_openid or _get_sender_id(event)},
                )
                if data.get("status") != "available":
                    await self._send_command_reply(event, str(data.get("detail") or "暂无开黑记录。"))
                    return
                if _plugin_bridge is not None:
                    _plugin_bridge.attach_structured_output(event, "lol_synergy", data)
                pname = data.get("player", {}).get("gameName") or "召唤师"
                cnt = len(data.get("teammates") or [])
                msg = f"已生成 {pname} 的本群开黑羁绊榜（共匹配到 {cnt} 位同队群友）。"
                await self._send_command_reply(
                    event,
                    msg,
                    html_doc=render_synergy_html(data, theme=theme),
                    width=780,
                )
            except Exception as exc:
                await self._send_command_reply(event, f"查询开黑羁绊失败：{exc}")
            return

        if sub == "compare":
            try:
                members_res = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/members")
                members = members_res.get("members") or []
                openids: list[str] = []
                if not arg and not mentioned:
                    openids = [m["qqOpenid"] for m in members if m.get("qqOpenid")][:6]
                else:
                    for uid in mentioned:
                        if uid not in openids:
                            openids.append(uid)
                    for token in re.split(r"[,，\s]+", arg):
                        if not token:
                            continue
                        qq, _, ok = await self._resolve_target_openid(event, gid, token)
                        if ok and qq and qq not in openids:
                            openids.append(qq)
                if not openids:
                    await self._send_command_reply(event, "本群暂无可对比的已授权成员。")
                    return
                data = await self._hub_request(
                    "POST",
                    f"/api/v1/bot/group/{quote(gid)}/compare",
                    json_body={"qqOpenids": openids[:6], "limit": 20},
                )
                if data.get("status") != "available" or not data.get("datasets"):
                    await self._send_command_reply(event, "暂未获取到可对比的对局数据。")
                    return
                if _plugin_bridge is not None:
                    _plugin_bridge.attach_structured_output(event, "lol_compare", data)
                url = data.get("shareUrl")
                msg = f"已生成 {len(data.get('datasets') or [])} 位群友的六维战力对比雷达。"
                if url:
                    msg += f"\n交互对比页：{url}"
                await self._send_command_reply(
                    event,
                    msg,
                    html_doc=render_compare_html(data, theme=theme),
                    width=820,
                )
            except Exception as exc:
                await self._send_command_reply(event, f"生成对比失败：{exc}")
            return

        if sub == "live":
            try:
                data = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/live")
                active = data.get("active") or []
                if not active:
                    await self._send_command_reply(event, "当前本群暂无正在对局中的已授权群友。")
                    return
                lines = []
                for a in active:
                    cz, _, _ = champion_info(a.get("championId"), a.get("championName"))
                    qlabel = queue_zh(a.get("queueId"), a.get("gameMode"))
                    lines.append(
                        f"• {a.get('gameName')}：{cz}（{qlabel}，"
                        f"{int(a.get('kills', 0))}/{int(a.get('deaths', 0))}/{int(a.get('assists', 0))}，"
                        f"已打 {fmt_elapsed_zh(a.get('gameTimeSec', 0))}）"
                    )
                await self._send_command_reply(
                    event,
                    "当前正在对局中的群友：\n" + "\n".join(lines),
                    html_doc=render_live_status_html(data, theme=theme),
                    width=760,
                )
            except Exception as exc:
                await self._send_command_reply(event, f"查询实时战况失败：{exc}")
            return

        if sub == "weekly":
            try:
                data = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/weekly", params={"days": 7})
                if _plugin_bridge is not None:
                    _plugin_bridge.attach_structured_output(event, "lol_weekly", data)
                cnt = len(data.get("players") or [])
                await self._send_command_reply(
                    event,
                    f"本群近 7 日英雄联盟战绩周报已生成（共 {cnt} 位活跃群友）。",
                    html_doc=render_weekly_digest_html(data, theme=theme),
                    width=780,
                )
            except Exception as exc:
                await self._send_command_reply(event, f"获取周报失败：{exc}")
            return

        if sub == "members":
            try:
                data = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/members")
                members = data.get("members") or []
                if not members:
                    await self._send_command_reply(
                        event,
                        "本群暂无已绑定且开启共享的召唤师。发送 /lol 绑定 游戏名#标签 即可加入。",
                    )
                    return
                lines = []
                for m in members:
                    tag_s = f"#{m.get('tagLine')}" if m.get("tagLine") else ""
                    nick_s = ""
                    if _member_names is not None and m.get("qqOpenid"):
                        nick = _member_names.resolve_member_name(gid, m.get("qqOpenid"), event=event, fallback="")
                        if nick and nick != "群友" and nick != m.get("gameName"):
                            nick_s = f"（群昵称：{nick}）"
                    lines.append(f"• {m.get('gameName')}{tag_s}{nick_s}")
                await self._send_command_reply(
                    event,
                    "本群已授权共享战绩的成员：\n" + "\n".join(lines),
                )
            except Exception as exc:
                await self._send_command_reply(event, f"查询成员列表失败：{exc}")
            return

        await self._send_command_reply(event, f"未知子命令「{sub}」，请发送 /lol 帮助 查看可用指令。")

    # ------------------------------------------------------------------
    # Low-frequency proactive pushers (debounced squad broadcast + weekly)
    # ------------------------------------------------------------------

    async def _push_to_group(
        self,
        group_id: str,
        text: str,
        html_doc: str | None = None,
        *,
        width: int = 840,
    ) -> bool:
        try:
            png: bytes | None = None
            if html_doc and AstrImage is not None:
                png = await self._render_card_png(html_doc, width=width)

            chain = self._build_chain(text, png)
            if self.scope is not None:
                return bool(await self.scope.push(group_id, chain))

            return bool(await self.context.send_message(f"{_PLATFORM_ID}:GroupMessage:{group_id}", chain))
        except Exception as exc:
            logger.warning("推送 Orianna 群消息失败（群 %s）：%s", group_id, exc)
            return False

    async def _squad_broadcast_loop(self) -> None:
        await asyncio.sleep(10)
        while True:
            try:
                res = await self._hub_request("GET", "/api/v1/bot/events/pending")
                events = res.get("events") or []
                for ev in events:
                    ev_id = ev.get("id")
                    gid = str(ev.get("groupId") or "")
                    pid = str(ev.get("platformId") or "")
                    game_id = int(ev.get("gameId") or 0)
                    members = ev.get("matchedMembers") or []

                    gcfg = self._read_group_cfg(gid)
                    min_members = int(gcfg.get("min_squad_members", 2))
                    if (
                        gcfg.get("enabled", True)
                        and gcfg.get("squad_broadcast", True)
                        and len(members) >= min_members
                    ):
                        try:
                            detail = await self._hub_request(
                                "GET", f"/api/v1/bot/group/{quote(gid)}/match/{quote(pid)}/{game_id}"
                            )
                            gm = detail.get("groupMembers") or []
                            win = any(bool(m.get("win")) for m in gm)
                            names = "、".join(m.get("gameName", "群友") for m in gm)
                            info = (detail.get("detail") or {}).get("match_info") or {}
                            qlabel = queue_zh(info.get("queue_id"), info.get("game_mode"))
                            dur = fmt_duration_zh(info.get("game_duration", 0))
                            summary = (
                                f"【车队完赛战报】{names} 刚刚结束了一局{qlabel}（{'胜利' if win else '惜败'} · {dur}）！"
                            )
                            share_url = detail.get("shareUrl") or ""
                            if share_url:
                                summary += f"\n完整十人与时间线复盘：{share_url}"
                            html_doc = render_match_review_html(detail, theme=gcfg["card_theme"])
                            await self._push_to_group(gid, summary, html_doc, width=840)
                        except Exception as exc:
                            logger.warning("车队完赛播报渲染或推送失败（事件 %s）：%s", ev_id, exc)

                    if ev_id is not None:
                        await self._hub_request("POST", f"/api/v1/bot/events/{ev_id}/ack")
            except asyncio.CancelledError:
                raise
            except Exception as exc:
                logger.debug("Orianna 车队轮询异常: %s", exc)

            await asyncio.sleep(self.poll_interval)

    async def _weekly_digest_loop(self) -> None:
        await asyncio.sleep(30)
        state_file = self.data_dir / "weekly_state.json"
        while True:
            try:
                now = datetime.now(_SHANGHAI)
                if now.weekday() == 6 and now.hour == self.weekly_hour:
                    week_key = f"{now.isocalendar().year}-W{now.isocalendar().week:02d}"
                    state: dict[str, str] = {}
                    if state_file.is_file():
                        try:
                            state = json.loads(state_file.read_text(encoding="utf-8-sig"))
                        except Exception:
                            state = {}

                    for gid in self._allowed_groups_list():
                        if state.get(gid) == week_key:
                            continue
                        gcfg = self._read_group_cfg(gid)
                        if not (gcfg.get("enabled", True) and gcfg.get("weekly_digest", True)):
                            continue
                        try:
                            data = await self._hub_request(
                                "GET", f"/api/v1/bot/group/{quote(gid)}/weekly", params={"days": 7}
                            )
                            players = data.get("players") or []
                            delivered = True
                            if players:
                                html_doc = render_weekly_digest_html(data, theme=gcfg["card_theme"])
                                delivered = await self._push_to_group(
                                    gid,
                                    f"【本群英雄联盟周报】过去 7 天共有 {len(players)} 位授权群友出战，清线风战报图卡已送达！",
                                    html_doc,
                                    width=780,
                                )
                            if delivered:
                                state[gid] = week_key
                                tmp = state_file.with_suffix(".json.tmp")
                                tmp.write_text(
                                    json.dumps(state, ensure_ascii=False, indent=2) + "\n",
                                    encoding="utf-8",
                                )
                                tmp.replace(state_file)
                        except Exception as exc:
                            logger.warning("发送群 %s 每周战报失败: %s", gid, exc)
            except asyncio.CancelledError:
                raise
            except Exception as exc:
                logger.debug("每周战报循环异常: %s", exc)

            await asyncio.sleep(600)

    async def terminate(self) -> None:
        for t in self._bg_tasks:
            t.cancel()
        self._bg_tasks.clear()
        self._bg_started = False
        await self.renderer.aclose()
        if self._http is not None and not self._http.closed:
            await self._http.close()
            self._http = None
