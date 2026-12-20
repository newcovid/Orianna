"""Simplified Chinese (zh-CN) localization helpers for League of Legends entities."""
from __future__ import annotations

import json
import re
from functools import lru_cache
from pathlib import Path
from typing import Any

_DATA_PATH = Path(__file__).with_name("zh_cn_data.json")

_GAME_MODES_ZH: dict[str, str] = {
    "CLASSIC": "经典模式",
    "ARAM": "极地大乱斗",
    "URF": "无限火力",
    "ARURF": "无限乱斗",
    "TFT": "云顶之弈",
    "CHERRY": "斗魂竞技场",
    "KIWI": "海克斯大乱斗",
    "SWIFTPLAY": "快速模式",
    "BRAWL": "神木之门",
    "PRACTICETOOL": "训练模式",
    "JADE": "翡翠乱斗",
    "ONEFORALL": "克隆大作战",
    "ULTBOOK": "终极魔典",
    "NEXUSBLITZ": "极限闪击",
    "STRAWBERRY": "无尽狂潮",
}

_POSITIONS_ZH: dict[str, str] = {
    "TOP": "上单",
    "JUNGLE": "打野",
    "MIDDLE": "中单",
    "MID": "中单",
    "BOTTOM": "下路",
    "BOT": "下路",
    "ADC": "下路",
    "UTILITY": "辅助",
    "SUPPORT": "辅助",
}

_ROLES_ZH: dict[str, str] = {
    "fighter": "战士",
    "mage": "法师",
    "assassin": "刺客",
    "marksman": "射手",
    "tank": "坦克",
    "support": "辅助",
}

_ANON_RE = re.compile(r"^(路人|匿名玩家|玩家)\s*[\(（]\s*([A-Za-z0-9_ '.-]+)\s*[\)）]$")
_ASCII_ONLY_RE = re.compile(r"^[A-Za-z0-9_ '.-]+$")

# Common English alias variations returned by Riot/SGP APIs
_ALIAS_SYNONYMS: dict[str, str] = {
    "wukong": "monkeyking",
    "fiddlesticks": "fiddlesticks",
    "kaisa": "kaisa",
    "khazix": "khazix",
    "chogath": "chogath",
    "velkoz": "velkoz",
    "kogmaw": "kogmaw",
    "reksai": "reksai",
    "belveth": "belveth",
    "ksante": "ksante",
    "leblanc": "leblanc",
    "drmundo": "drmundo",
    "jarvaniv": "jarvaniv",
    "masteryi": "masteryi",
    "missfortune": "missfortune",
    "tahmkench": "tahmkench",
    "twistedfate": "twistedfate",
    "xinzhao": "xinzhao",
    "aurelionsol": "aurelionsol",
    "leesin": "leesin",
    "renataglasc": "renata",
    "nunuwillump": "nunu",
}


@lru_cache(maxsize=1)
def _load_catalog() -> dict[str, Any]:
    if not _DATA_PATH.is_file():
        return {"champions_by_id": {}, "champions_by_alias": {}, "queues": {}}
    try:
        return json.loads(_DATA_PATH.read_text(encoding="utf-8"))
    except Exception:
        return {"champions_by_id": {}, "champions_by_alias": {}, "queues": {}}


def _normalize_alias(raw: str) -> str:
    cleaned = re.sub(r"[^a-z0-9_]", "", (raw or "").strip().lower())
    return _ALIAS_SYNONYMS.get(cleaned, cleaned)


def champion_info(
    champion_id: Any = None,
    champion_name: Any = None,
) -> tuple[str, str, str]:
    """Return (display_zh, title_zh, primary_role) for a champion."""
    cat = _load_catalog()
    by_id: dict[str, list[str]] = cat.get("champions_by_id") or {}
    by_alias: dict[str, str] = cat.get("champions_by_alias") or {}

    entry: list[str] | None = None
    try:
        cid_int = int(champion_id)
        if cid_int > 0:
            entry = by_id.get(str(cid_int))
    except (TypeError, ValueError):
        pass

    raw_name = str(champion_name or "").strip()
    if entry is None and raw_name:
        lower = raw_name.lower()
        cid_str = by_alias.get(lower) or by_alias.get(_normalize_alias(raw_name))
        if not cid_str and lower.startswith("jade_"):
            cid_str = by_alias.get(lower[5:]) or by_alias.get(_normalize_alias(lower[5:]))
        if cid_str:
            entry = by_id.get(cid_str)

    if entry and len(entry) >= 3:
        return entry[0], entry[1], entry[2]

    if raw_name:
        return raw_name, "", "fighter"
    try:
        cid_int = int(champion_id)
        if cid_int > 0:
            return f"英雄#{cid_int}", "", "fighter"
    except (TypeError, ValueError):
        pass
    return "未知英雄", "", "fighter"


def champion_zh(champion_id: Any = None, champion_name: Any = None) -> str:
    return champion_info(champion_id, champion_name)[0]


def champion_title_zh(champion_id: Any = None, champion_name: Any = None) -> str:
    return champion_info(champion_id, champion_name)[1]


def champion_role(champion_id: Any = None, champion_name: Any = None) -> str:
    return champion_info(champion_id, champion_name)[2]


def role_label_zh(role: str) -> str:
    return _ROLES_ZH.get((role or "").lower(), "战士")


def position_zh(position: Any) -> str:
    key = str(position or "").strip().upper()
    return _POSITIONS_ZH.get(key, "")


def queue_zh(queue_id: Any = None, game_mode: Any = None) -> str:
    cat = _load_catalog()
    queues: dict[str, str] = cat.get("queues") or {}
    try:
        qid = int(queue_id)
        if qid in (0, -1):
            qid = None
    except (TypeError, ValueError):
        qid = None

    if qid is not None and str(qid) in queues:
        return queues[str(qid)]

    mode = str(game_mode or "").strip().upper()
    if mode and mode in _GAME_MODES_ZH:
        return _GAME_MODES_ZH[mode]

    if qid is not None:
        return f"模式 {qid}"
    return "自定义对局"


def localize_player_name(
    raw_name: Any,
    champion_id: Any = None,
    champion_name: Any = None,
) -> str:
    """Localize anonymized labels like '路人(Draven)' into '路人（德莱文）'."""
    text = str(raw_name or "").strip()
    if not text:
        cz = champion_zh(champion_id, champion_name)
        return f"路人（{cz}）" if cz and cz != "未知英雄" else "召唤师"

    m = _ANON_RE.match(text)
    if m:
        prefix = m.group(1)
        inner = m.group(2).strip()
        cz = champion_zh(champion_id, inner or champion_name)
        return f"{prefix}（{cz}）"

    return text


def fmt_num_zh(val: Any) -> str:
    """Format large numbers in Chinese style (e.g. 67332 -> '6.7万', 9420 -> '9,420')."""
    try:
        num = float(val)
    except (TypeError, ValueError):
        return "0"
    neg = num < 0
    abs_num = abs(num)
    if abs_num >= 10000:
        s = f"{abs_num / 10000:.1f}万"
    else:
        s = f"{int(round(abs_num)):,}"
    return f"-{s}" if neg else s


def fmt_duration_zh(seconds: Any) -> str:
    """Format duration in Chinese (e.g. 1189 -> '19分49秒')."""
    try:
        sec = max(0, int(round(float(seconds))))
    except (TypeError, ValueError):
        return "0分00秒"
    m, s = divmod(sec, 60)
    if m >= 60:
        h, m = divmod(m, 60)
        return f"{h}时{m:02d}分"
    return f"{m}分{s:02d}秒"


def fmt_elapsed_zh(seconds: Any) -> str:
    """Format live match elapsed time in Chinese (e.g. 1120 -> '18分钟')."""
    try:
        sec = max(0, int(round(float(seconds))))
    except (TypeError, ValueError):
        return "刚开局"
    mins = sec // 60
    if mins <= 0:
        return "刚开局"
    return f"{mins}分钟"


def multikill_zh(record: dict[str, Any]) -> str:
    """Return highest notable multi-kill badge in Chinese."""
    if int(record.get("penta_kills") or 0) > 0:
        return "五杀"
    if int(record.get("quadra_kills") or 0) > 0:
        return "四杀"
    if int(record.get("triple_kills") or 0) > 0:
        return "三杀"
    if int(record.get("double_kills") or 0) > 0:
        return "双杀"
    return ""


def live_state_zh(state: Any) -> str:
    s = str(state or "").strip().lower()
    mapping = {
        "inprogress": "对局中",
        "in_game": "对局中",
        "ingame": "对局中",
        "champselect": "选人阶段",
        "champ_select": "选人阶段",
        "loading": "加载中",
        "lobby": "组队大厅",
    }
    return mapping.get(s, "对局中" if not s or _ASCII_ONLY_RE.match(s) else str(state))


def item_zh(item_id: Any) -> str:
    """Resolve League item ID to Simplified Chinese item name."""
    cat = _load_catalog()
    items: dict[str, str] = cat.get("items") or {}
    try:
        iid = int(float(item_id))
    except (TypeError, ValueError):
        raw = str(item_id or "").strip()
        return raw if raw else "未知装备"
    if iid <= 0:
        return "空装备栏"
    return items.get(str(iid)) or f"装备#{iid}"


def augment_info(augment_id: Any) -> tuple[str, int]:
    """Return (name_zh, tier) for an Arena/ARAM Mayhem augment (3=棱彩, 2=黄金, 1=白银, 0=未知)."""
    cat = _load_catalog()
    augments: dict[str, Any] = cat.get("augments") or {}
    try:
        aid = int(float(augment_id))
    except (TypeError, ValueError):
        raw = str(augment_id or "").strip()
        return (raw if raw else "未知符文"), 0
    if aid <= 0:
        return "无符文", 0
    entry = augments.get(str(aid))
    if isinstance(entry, list) and entry:
        name = str(entry[0] or f"符文#{aid}")
        tier = int(entry[1]) if len(entry) > 1 and entry[1] is not None else 0
        return name, tier
    if isinstance(entry, str) and entry:
        return entry, 0
    return f"符文#{aid}", 0


def augment_zh(augment_id: Any) -> str:
    return augment_info(augment_id)[0]


def augment_tier_label_zh(tier: Any) -> str:
    try:
        t = int(tier)
    except (TypeError, ValueError):
        return ""
    return {3: "棱彩", 2: "黄金", 1: "白银"}.get(t, "")


def spell_zh(spell_id: Any) -> str:
    """Resolve summoner spell ID to Simplified Chinese name."""
    cat = _load_catalog()
    spells: dict[str, str] = cat.get("spells") or {}
    try:
        sid = int(float(spell_id))
    except (TypeError, ValueError):
        raw = str(spell_id or "").strip()
        return raw if raw else "未知技能"
    if sid <= 0:
        return "未知技能"
    return spells.get(str(sid)) or f"技能#{sid}"


def resolve_category_zh(field: str, value: Any) -> tuple[str, dict[str, Any]]:
    """Resolve a grouped/category column value to (display_zh, meta)."""
    if value is None or str(value).strip() in {"", "None", "null"}:
        return "未知", {}

    f = str(field or "").strip().lower()
    if f == "champion_id":
        cz, title, role = champion_info(champion_id=value)
        return cz, {"kind": "champion", "title": title, "role": role}
    if f == "champion_name":
        cz, title, role = champion_info(champion_name=value)
        return cz, {"kind": "champion", "title": title, "role": role}
    if f in {"item_id", "item0", "item1", "item2", "item3", "item4", "item5", "item6"}:
        return item_zh(value), {"kind": "item"}
    if f in {
        "augment_id",
        "player_augment_1",
        "player_augment_2",
        "player_augment_3",
        "player_augment_4",
        "player_augment_5",
        "player_augment_6",
    }:
        aname, tier = augment_info(value)
        return aname, {"kind": "augment", "tier": tier, "tierLabel": augment_tier_label_zh(tier)}
    if f == "queue_id":
        return queue_zh(queue_id=value), {"kind": "queue"}
    if f == "game_mode":
        return queue_zh(game_mode=value), {"kind": "queue"}
    if f in {"position", "individual_position"}:
        pos = position_zh(value)
        return (pos or str(value)), {"kind": "position"}
    if f in {"spell1_id", "spell2_id"}:
        return spell_zh(value), {"kind": "spell"}
    if f == "win":
        try:
            w = bool(int(float(value))) if not isinstance(value, bool) else value
        except (TypeError, ValueError):
            w = str(value).strip().lower() in {"true", "1", "yes", "win"}
        return ("胜利" if w else "落败"), {"kind": "win", "win": w}
    if f == "team_id":
        try:
            tid = int(float(value))
            if tid == 100:
                return "蓝色方", {"kind": "team"}
            if tid == 200:
                return "红色方", {"kind": "team"}
        except (TypeError, ValueError):
            pass
    return str(value), {}


def enrich_dataset_row(row: dict[str, Any]) -> dict[str, Any]:
    """Return a shallow copy of a query row enriched with zh-CN companion columns."""
    out = dict(row)
    if "champion_id" in row and row["champion_id"] is not None:
        out["champion_zh"] = champion_zh(champion_id=row["champion_id"], champion_name=row.get("champion_name"))
    elif "champion_name" in row and row["champion_name"]:
        out["champion_zh"] = champion_zh(champion_name=row["champion_name"])

    if "queue_id" in row and row["queue_id"] is not None:
        out["queue_zh"] = queue_zh(queue_id=row["queue_id"], game_mode=row.get("game_mode"))
    elif "game_mode" in row and row["game_mode"]:
        out["queue_zh"] = queue_zh(game_mode=row["game_mode"])

    pos_val = row.get("position") if "position" in row else row.get("individual_position")
    if pos_val is not None and str(pos_val).strip():
        out["position_zh"] = position_zh(pos_val) or str(pos_val)

    if "item_id" in row and row["item_id"] is not None:
        out["item_zh"] = item_zh(row["item_id"])

    if "augment_id" in row and row["augment_id"] is not None:
        aname, atier = augment_info(row["augment_id"])
        out["augment_zh"] = aname
        if atier:
            out["augment_tier"] = atier
            out["augment_tier_zh"] = augment_tier_label_zh(atier)

    if "spell1_id" in row and row["spell1_id"] is not None:
        out["spell1_zh"] = spell_zh(row["spell1_id"])
    if "spell2_id" in row and row["spell2_id"] is not None:
        out["spell2_zh"] = spell_zh(row["spell2_id"])

    return out
