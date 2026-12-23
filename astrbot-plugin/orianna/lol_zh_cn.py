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

_ANON_RE = re.compile(r"^(路人|匿名玩家|玩家|召唤师)\s*[\(（]\s*([A-Za-z0-9_ '.\-&]+)\s*[\)）]$")
_ASCII_ONLY_RE = re.compile(r"^[A-Za-z0-9_ '.-]+$")

# Canonical functional item ID sets (aligned with orianna-core/src/metrics.rs,
# covering Summoner's Rift, ARAM, Mayhem 2400, and Arena 1700/1750 mode variants).
ANTI_HEAL_COMPLETED_IDS: frozenset[int] = frozenset({
    3033, 223033,                 # 凡性的提醒
    3165, 223165, 773165,         # 莫雷洛秘典
    3075, 223075, 323075, 773075, # 荆棘之甲
    6609, 226609,                 # 炼金朋克链锯剑
    3011, 223011,                 # 炼金科技纯化器（历史版本）
})
ANTI_HEAL_COMPONENT_IDS: frozenset[int] = frozenset({
    3123, 773123,                 # 死刑宣告
    3916,                         # 湮灭宝珠
    3076,                         # 棘刺背心
})
ANTI_HEAL_ITEM_IDS: frozenset[int] = ANTI_HEAL_COMPLETED_IDS | ANTI_HEAL_COMPONENT_IDS
ANTI_SHIELD_ITEM_IDS: frozenset[int] = frozenset({
    6695, 226695,                 # 巨蛇之牙
})

_ITEM_TAG_SYNONYMS: dict[str, set[str]] = {
    "anti_heal": {"重伤", "减疗", "克制回血", "克制治疗", "回血", "治疗", "anti_heal", "antiheal", "grievous"},
    "anti_shield": {"破盾", "克制护盾", "削盾", "护盾", "anti_shield", "antishield", "serpent"},
}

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


def item_tags(item_id: Any) -> list[str]:
    """Return functional tags for notable counter items (e.g. anti_heal, anti_shield)."""
    try:
        iid = int(float(item_id))
    except (TypeError, ValueError):
        return []
    tags: list[str] = []
    if iid in ANTI_HEAL_COMPLETED_IDS:
        tags.extend(["anti_heal", "anti_heal_completed"])
    elif iid in ANTI_HEAL_COMPONENT_IDS:
        tags.extend(["anti_heal", "anti_heal_component"])
    if iid in ANTI_SHIELD_ITEM_IDS:
        tags.append("anti_shield")
    return tags


def search_items_zh(keyword: str, limit: int = 30) -> list[dict[str, Any]]:
    """Search item IDs by Chinese name or functional tag (e.g. '重伤', '破盾', '巨蛇', '凡性')."""
    raw = str(keyword or "").strip()
    if not raw:
        return []
    tokens = [t.strip().lower() for t in re.split(r"[\s,，、/]+", raw) if t.strip()]
    if not tokens:
        return []

    cat = _load_catalog()
    items: dict[str, str] = cat.get("items") or {}

    want_ah = any(t in _ITEM_TAG_SYNONYMS["anti_heal"] for t in tokens)
    want_as = any(t in _ITEM_TAG_SYNONYMS["anti_shield"] for t in tokens)

    results: list[dict[str, Any]] = []
    seen: set[int] = set()

    def _add(iid: int) -> None:
        if iid <= 0 or iid in seen:
            return
        seen.add(iid)
        results.append(
            {
                "id": iid,
                "name": items.get(str(iid)) or f"装备#{iid}",
                "tags": item_tags(iid),
            }
        )

    if want_ah:
        for iid in sorted(ANTI_HEAL_COMPLETED_IDS):
            _add(iid)
        for iid in sorted(ANTI_HEAL_COMPONENT_IDS):
            _add(iid)
    if want_as:
        for iid in sorted(ANTI_SHIELD_ITEM_IDS):
            _add(iid)

    # Also search item Chinese names for specific item queries
    name_tokens = [
        t
        for t in tokens
        if t not in {"重伤", "减疗", "破盾", "克制", "装备", "item", "items", "anti_heal", "anti_shield", "治疗", "护盾", "回血", "回复", "对手", "对面"}
    ]
    if name_tokens:
        for sid, sname in sorted(items.items(), key=lambda kv: int(kv[0]) if kv[0].isdigit() else 0):
            low_name = str(sname or "").lower()
            if any(t in low_name or t == sid for t in name_tokens):
                try:
                    _add(int(sid))
                except ValueError:
                    continue
                if len(results) >= limit:
                    break

    return results[:limit]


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


def perk_zh(perk_id: Any) -> str:
    """Resolve Runes Reforged perk/style/stat-shard ID to Simplified Chinese name."""
    if perk_id is None or isinstance(perk_id, bool):
        return ""
    if isinstance(perk_id, str) and not perk_id.strip():
        return ""
    cat = _load_catalog()
    perks: dict[str, str] = cat.get("perks") or {}
    try:
        pid = int(float(perk_id))
    except (TypeError, ValueError):
        return str(perk_id).strip()
    if pid <= 0:
        return ""
    return perks.get(str(pid)) or f"符文#{pid}"


_SUMMONER_DAMAGE_SPELLS_ZH: list[tuple[str, str]] = [
    ("summonerdot", "引燃"),
    ("summonersmite", "惩戒"),
    ("avatarsmite", "惩戒"),
    ("summonersnowball", "雪球"),
    ("snowballfollowup", "雪球"),
    ("summonerexhaust", "虚弱"),
    ("summonerbarrier", "屏障"),
    ("summonerheal", "治疗"),
    ("summonerflash", "闪现"),
    ("summonerhaste", "幽灵疾步"),
    ("summonerteleport", "传送"),
    ("summonerboost", "净化"),
]

_EFFECT_DAMAGE_SPELLS_ZH: list[tuple[str, str]] = [
    ("electrocute", "电刑"),
    ("darkharvest", "黑暗收割"),
    ("arcanecomet", "奥术彗星"),
    ("summonaery", "召唤：艾黎"),
    ("scorch", "焦灼"),
    ("graspoftheundying", "不灭之握"),
    ("perkgrasp", "不灭之握"),
    ("presstheattack", "强攻"),
    ("firststrike", "先攻"),
    ("cheapshot", "恶意中伤"),
    ("suddenimpact", "猛然冲击"),
    ("aftershock", "余震"),
    ("liandry", "兰德里的折磨"),
    ("item6653", "兰德里的折磨"),
    ("blackfiretorch", "黯炎火炬"),
    ("malignance", "残疫"),
    ("luden", "卢登的伙伴"),
    ("stormsurge", "风暴狂涌"),
    ("collector", "收集者"),
    ("sunfire", "日炎/献祭"),
    ("immolate", "日炎/献祭"),
    ("hollowradiance", "璀璨虚空"),
    ("unendingdespair", "无终恨意"),
    ("thornmail", "荆棘之甲"),
    ("heartsteel", "心之钢"),
    ("bladeoftheruinedking", "破败王者之刃"),
    ("swordoffeastandfamine", "破败王者之刃"),
    ("botrk", "破败王者之刃"),
    ("kraken", "海妖杀手"),
    ("statikk", "斯塔缇克电刃"),
    ("lichbane", "巫妖之祸"),
    ("trinityforce", "三相之力"),
    ("iceborn", "冰脉护手"),
    ("sheen", "耀光/咒刃"),
    ("itemeclipse", "星蚀"),
    ("item6692", "星蚀"),
    ("eclipseproc", "星蚀"),
    ("sunderedsky", "焚天"),
    ("hextechalternator", "海克斯科技发电机"),
    ("hydra", "九头蛇效果"),
    ("tiamat", "提亚马特"),
    ("redbuff", "红Buff灼烧"),
    ("blessingofthelizardelder", "红Buff灼烧"),
    ("elderdragon", "远古龙灼烧"),
]

_BASIC_ATTACK_RE = re.compile(r"(?:^basic_attack$|basicattack\d*$|critattack\d*$)", re.IGNORECASE)
_SLOT_LETTERS = ("Q", "W", "E", "R")


def _resolve_champion_id_str(champion_id: Any = None, champion_name: Any = None) -> str:
    try:
        cid_int = int(champion_id)
        if cid_int > 0:
            return str(cid_int)
    except (TypeError, ValueError):
        pass
    raw_name = str(champion_name or "").strip()
    if not raw_name:
        return ""
    cat = _load_catalog()
    by_alias: dict[str, str] = cat.get("champions_by_alias") or {}
    lower = raw_name.lower()
    cid_str = by_alias.get(lower) or by_alias.get(_normalize_alias(raw_name))
    if not cid_str and lower.startswith("jade_"):
        cid_str = by_alias.get(lower[5:]) or by_alias.get(_normalize_alias(lower[5:]))
    return str(cid_str or "")


def damage_spell_zh(
    spell_name: Any,
    spell_slot: Any = None,
    *,
    champion_id: Any = None,
    champion_name: Any = None,
    source_type: str = "",
) -> str:
    """Resolve Riot internal lethal damage `spellName` / `spellSlot` to readable zh-CN."""
    raw = str(spell_name or "").strip()
    low = raw.lower()
    stype = str(source_type or "").strip().upper()

    # Non-champion environment sources
    if stype == "TOWER":
        return "防御塔攻击"
    if stype == "MINION":
        return "小兵攻击"
    if stype == "MONSTER":
        return "野怪攻击"

    # Basic attacks (including YasuoBasicAttack / JinxCritAttack variants)
    if low and _BASIC_ATTACK_RE.search(low):
        return "普攻"

    cat = _load_catalog()
    champ_spells: dict[str, list[str]] = cat.get("champion_spells") or {}
    spell_ids: dict[str, str] = cat.get("spell_ids") or {}
    cid_str = _resolve_champion_id_str(champion_id, champion_name)

    # Exact ability slot (0=Q, 1=W, 2=E, 3=R) from SGP victimDamageReceived.spellSlot
    # MUST run BEFORE broad summoner/item substring checks so spells like NunuWSnowballMissile,
    # MorganaWTorment, MalzaharRNetherGrasp, and LeonaSolarEclipse are never mislabeled.
    slot_int: int | None = None
    if spell_slot is not None and not isinstance(spell_slot, bool):
        try:
            slot_int = int(spell_slot)
        except (TypeError, ValueError):
            slot_int = None

    if slot_int is not None and 0 <= slot_int <= 3:
        sp_list = champ_spells.get(cid_str) if cid_str else None
        if sp_list and slot_int < len(sp_list) and sp_list[slot_int]:
            return f"{_SLOT_LETTERS[slot_int]}·{sp_list[slot_int]}"
        return f"{_SLOT_LETTERS[slot_int]}技能"

    # Exact DDragon internal spell ID match (works even on legacy timelines without spellSlot)
    if low and low in spell_ids:
        return spell_ids[low]

    # Prefix-based Q/W/E/R inference for variant internal names like `YasuoQ3Wrapper`
    # or `NunuWSnowballMissile` using CamelCase boundary checks on `raw`.
    alias_norm = _normalize_alias(str(champion_name or ""))
    is_champ_prefixed = bool(alias_norm and low.startswith(alias_norm))
    if low and cid_str and is_champ_prefixed:
        sp_list = champ_spells.get(cid_str)
        raw_rest = raw[len(alias_norm):].lstrip("_")
        m = re.match(r"^([QWER])(?:$|[0-9_A-Z])", raw_rest)
        if sp_list and m:
            idx = "QWER".index(m.group(1))
            if idx < len(sp_list) and sp_list[idx]:
                return f"{_SLOT_LETTERS[idx]}·{sp_list[idx]}"
            return f"{_SLOT_LETTERS[idx]}技能"

    # Known summoner spells & rune/item/buff effects (never override champion-prefixed spells)
    if low and not is_champ_prefixed:
        for token, zh in _SUMMONER_DAMAGE_SPELLS_ZH:
            if token in low:
                return zh
        for token, zh in _EFFECT_DAMAGE_SPELLS_ZH:
            if token in low:
                return zh

    if slot_int in (4, 5):
        return "召唤师技能"
    if slot_int is not None and 6 <= slot_int <= 12:
        return "装备特效"
    if slot_int == 63 or "passive" in low:
        sp_list = champ_spells.get(cid_str) if cid_str else None
        if sp_list and len(sp_list) >= 5 and sp_list[4] and ("passive" in low or slot_int == 63):
            if "item" not in low and "perk" not in low:
                return f"被动·{sp_list[4]}"
        return "被动/装备特效"

    if low.startswith("item"):
        return "装备特效"
    return raw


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
    if f in {
        "perk_primary_style",
        "perk_sub_style",
        "perk0",
        "perk1",
        "perk2",
        "perk3",
        "perk4",
        "perk5",
    }:
        pname = perk_zh(value)
        return (pname or "无符文"), {"kind": "perk"}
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
        itags = item_tags(row["item_id"])
        if itags:
            out["item_tags"] = itags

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

    main_slot_ids: list[int] = []
    for idx in range(7):
        ik = f"item{idx}"
        if ik in row and row[ik] is not None:
            try:
                iid = int(float(row[ik]))
                if iid > 0:
                    out[f"{ik}_zh"] = item_zh(iid)
                    if idx < 6:
                        main_slot_ids.append(iid)
            except (TypeError, ValueError):
                pass
    if main_slot_ids:
        if "has_anti_heal" not in out:
            out["has_anti_heal"] = 1 if any(i in ANTI_HEAL_ITEM_IDS for i in main_slot_ids) else 0
        if "has_anti_shield" not in out:
            out["has_anti_shield"] = 1 if any(i in ANTI_SHIELD_ITEM_IDS for i in main_slot_ids) else 0

    for pk in (
        "perk_primary_style",
        "perk_sub_style",
        "perk0",
        "perk1",
        "perk2",
        "perk3",
        "perk4",
        "perk5",
    ):
        if pk in row and row[pk] is not None:
            pzh = perk_zh(row[pk])
            if pzh:
                out[f"{pk}_zh"] = pzh

    return out
