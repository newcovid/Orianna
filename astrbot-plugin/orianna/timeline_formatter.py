"""Low-token Simplified Chinese formatters for Orianna Hub precomputed timeline slices.

Converts compact Rust `timeline_analytics` slices into ultra-dense, zh-CN localized JSON
structures ready for LLM coaching without ever passing raw per-minute frames or raw event dumps.
"""
from __future__ import annotations

import re
from typing import Any

from .lol_zh_cn import (
    champion_zh,
    damage_spell_zh,
    fmt_duration_zh,
    item_zh,
    localize_player_name,
    position_zh,
    queue_zh,
)

_EMBEDDED_ANON_RE = re.compile(r"(路人|召唤师)[(（]([^)）]+)[)）]")


def _localize_embedded_anon(text: Any) -> str:
    s = str(text or "")
    if not s:
        return ""

    def _repl(m: re.Match[str]) -> str:
        prefix = m.group(1)
        inner = m.group(2).strip()
        cz = champion_zh(None, inner)
        if cz and cz != "未知英雄":
            return f"{prefix}（{cz}）"
        return m.group(0)

    return _EMBEDDED_ANON_RE.sub(_repl, s)


def _fmt_actor(
    raw_name: Any,
    champion_id: Any = None,
    champion_name: Any = None,
    *,
    team_id: Any = None,
) -> str:
    cz = champion_zh(champion_id, champion_name)
    pname = localize_player_name(raw_name, champion_id, champion_name)
    if cz and cz != "未知英雄" and cz not in pname:
        tag = f"{pname}({cz})"
    else:
        tag = pname
    if team_id in (100, 200):
        return f"{team_zh(team_id)} {tag}"
    return tag

_ITEM_CATEGORY_ZH: dict[str, str] = {
    "completed": "成装",
    "boots": "二级鞋",
    "control_ward": "控制守卫",
    "trinket": "饰品",
}

_TEAM_ZH: dict[int, str] = {
    100: "蓝方",
    200: "红方",
}


def team_zh(team_id: Any) -> str:
    try:
        tid = int(team_id)
    except (TypeError, ValueError):
        return "中立"
    return _TEAM_ZH.get(tid, "中立")


def compact_player_tag(ref: dict[str, Any] | None, *, include_team: bool = False) -> str:
    """Format CompactPlayerRef into a low-token tag, e.g. 'Alice(亚索/上单)' or '蓝方 路人（劫）(上单)'."""
    if not isinstance(ref, dict):
        return "防御塔/野怪"
    cid = ref.get("championId")
    cname = ref.get("championName")
    cz = champion_zh(cid, cname)
    raw_name = ref.get("name") or ""
    pname = localize_player_name(raw_name, cid, cname)
    pos = position_zh(ref.get("position"))

    # Avoid duplicating champion name when pname is already "路人（亚索）"
    if cz and cz != "未知英雄" and cz in pname:
        inner = pos
    elif cz and cz != "未知英雄":
        inner = f"{cz}/{pos}" if pos else cz
    else:
        inner = pos

    tag = f"{pname}({inner})" if inner else pname
    if include_team and ref.get("team") in (100, 200):
        return f"{team_zh(ref.get('team'))} {tag}"
    return tag


def compact_damage_sources(sources: list[dict[str, Any]] | None) -> list[dict[str, Any]]:
    """Format Top-3 lethal damage sources compactly in zh-CN."""
    out: list[dict[str, Any]] = []
    for src in (sources or [])[:3]:
        if not isinstance(src, dict):
            continue
        stype = str(src.get("sourceType") or "")
        if stype == "CHAMPION" or src.get("championId"):
            cz = champion_zh(src.get("championId"), src.get("championName"))
            name = localize_player_name(src.get("sourceName"), src.get("championId"), src.get("championName"))
            who = name if (not cz or cz == "未知英雄" or cz in name) else f"{name}({cz})"
        else:
            who = str(src.get("sourceName") or "环境伤害")

        entry: dict[str, Any] = {
            "source": who,
            "dmg": int(src.get("totalDamage") or 0),
        }
        phys = int(src.get("physical") or 0)
        mag = int(src.get("magic") or 0)
        tru = int(src.get("trueDamage") or 0)
        mix_bits = []
        if phys > 0:
            mix_bits.append(f"物{phys}")
        if mag > 0:
            mix_bits.append(f"法{mag}")
        if tru > 0:
            mix_bits.append(f"真{tru}")
        if mix_bits:
            entry["mix"] = "/".join(mix_bits)
        spell = str(src.get("topSpell") or "").strip()
        spell_slot = src.get("spellSlot")
        if spell or spell_slot is not None or stype in ("TOWER", "MINION", "MONSTER"):
            sp_zh = damage_spell_zh(
                spell,
                spell_slot,
                champion_id=src.get("championId"),
                champion_name=src.get("championName"),
                source_type=stype,
            )
            if sp_zh:
                entry["topSpell"] = sp_zh
        out.append(entry)
    return out


def _compact_first_death(fd: dict[str, Any] | None) -> dict[str, Any] | None:
    if not isinstance(fd, dict):
        return None
    out: dict[str, Any] = {
        "time": fd.get("mmSs"),
        "victim": compact_player_tag(fd.get("victim"), include_team=True),
        "killer": compact_player_tag(fd.get("killer")),
        "assists": int(fd.get("assistsCount") or 0),
    }
    if fd.get("zone"):
        out["zone"] = fd["zone"]
    if fd.get("shutdownBounty"):
        out["shutdownGold"] = int(fd["shutdownBounty"])
    srcs = compact_damage_sources(fd.get("topDamageSources"))
    if srcs:
        out["topDamageSources"] = srcs
    return out


def _compact_match_header(match_info: dict[str, Any] | None) -> dict[str, Any]:
    info = match_info or {}
    return {
        "platformId": info.get("platformId"),
        "gameId": info.get("gameId"),
        "queue": queue_zh(info.get("queueId"), info.get("gameMode")),
        "duration": fmt_duration_zh(info.get("gameDuration", 0)),
    }


def format_overview_slice(data: dict[str, Any], match_info: dict[str, Any] | None = None) -> dict[str, Any]:
    """Compact zh-CN overview slice (~400-700 tokens)."""
    d = data or {}
    mb = d.get("maxBlueLead") or {}
    mr = d.get("maxRedLead") or {}
    fb = d.get("firstBlood")
    fb_out = None
    if isinstance(fb, dict):
        fb_out = {
            "time": fb.get("mmSs"),
            "killer": compact_player_tag(fb.get("killer"), include_team=True),
            "victim": compact_player_tag(fb.get("victim")),
            "solo": bool(fb.get("solo")),
            "zone": fb.get("zone") or "",
        }

    obj_index = []
    for item in d.get("objectiveFightIndex") or []:
        if not isinstance(item, dict):
            continue
        obj_index.append(
            {
                "id": item.get("fightIndex"),
                "time": item.get("mmSs"),
                "objective": item.get("objectiveLabel"),
                "winner": team_zh(item.get("securedByTeam")),
                "kills": f"蓝{item.get('killsBlue', 0)}-红{item.get('killsRed', 0)}",
                "goldSwingBlue": int(item.get("goldSwingBlue") or 0),
                "contested": bool(item.get("contested")),
            }
        )

    gold_curve = [
        f"{p.get('mmSs')}({int(p.get('goldDiffBlue') or 0):+d})"
        for p in (d.get("goldCurveCompact") or [])
        if isinstance(p, dict)
    ]

    tp_brief = [
        {
            "rank": t.get("rank"),
            "window": f"{t.get('startMmSs')}-{t.get('endMmSs')}",
            "swingBlue": int(t.get("goldSwingBlue") or 0),
            "summary": t.get("summary"),
        }
        for t in (d.get("turningPointsBrief") or [])
        if isinstance(t, dict)
    ]

    mb_val = int(mb.get("goldDiffBlue") or 0)
    mr_val = int(mr.get("goldDiffBlue") or 0)
    max_blue_text = f"+{mb_val} @ {mb.get('mmSs', '00:00')}" if mb_val > 0 else "未曾领先"
    max_red_text = f"+{abs(mr_val)} @ {mr.get('mmSs', '00:00')}" if mr_val < 0 else "未曾领先"

    out: dict[str, Any] = {
        "hasRichEvents": bool(d.get("hasRichEvents")),
        "duration": d.get("durationMmSs"),
        "goldPeaks": {
            "maxBlueLead": max_blue_text,
            "maxRedLead": max_red_text,
            "finalBlueDiff": int(d.get("finalGoldDiffBlue") or 0),
        },
        "goldCurveBlue": gold_curve,
        "firstBlood": fb_out,
        "laningHeadline": d.get("laningHeadline") or "",
        "turningPointsTop3": tp_brief,
        "objectiveFights": obj_index,
        "majorTeamfightsCount": int(d.get("majorTeamfightsCount") or 0),
    }
    if match_info:
        out["match"] = _compact_match_header(match_info)
    return out


def format_laning_slice(data: dict[str, Any], match_info: dict[str, Any] | None = None) -> dict[str, Any]:
    """Compact zh-CN laning phase slice (5/10/14 min diffs, plates, solo kills)."""
    d = data or {}
    fb = d.get("firstBlood")
    fb_out = None
    if isinstance(fb, dict):
        fb_out = {
            "time": fb.get("mmSs"),
            "killer": compact_player_tag(fb.get("killer"), include_team=True),
            "victim": compact_player_tag(fb.get("victim")),
            "solo": bool(fb.get("solo")),
            "zone": fb.get("zone") or "",
        }

    solos = []
    for sk in (d.get("soloKillsEarly") or [])[:8]:
        if not isinstance(sk, dict):
            continue
        item: dict[str, Any] = {
            "time": sk.get("mmSs"),
            "killer": compact_player_tag(sk.get("killer"), include_team=True),
            "victim": compact_player_tag(sk.get("victim")),
            "zone": sk.get("zone") or "",
        }
        srcs = compact_damage_sources(sk.get("topDamageSources"))
        if srcs:
            item["topDamageSources"] = srcs
        solos.append(item)

    matchups = []
    for lm in d.get("laneMatchups") or []:
        if not isinstance(lm, dict):
            continue
        snaps = []
        for s in lm.get("snapshots") or []:
            if not isinstance(s, dict):
                continue
            b_lane = int(s.get("blueLaneCs") or 0)
            b_jg = int(s.get("blueJungleCs") or 0)
            r_lane = int(s.get("redLaneCs") or 0)
            r_jg = int(s.get("redJungleCs") or 0)
            b_cs_split = f"(线{b_lane}+野{b_jg})" if (b_lane + b_jg) > 0 else ""
            r_cs_split = f"(线{r_lane}+野{r_jg})" if (r_lane + r_jg) > 0 else ""
            snaps.append(
                {
                    "min": s.get("minute"),
                    "goldDiffBlue": int(s.get("goldDiff") or 0),
                    "xpDiffBlue": int(s.get("xpDiff") or 0),
                    "csDiffBlue": int(s.get("csDiff") or 0),
                    "blue": f"{s.get('blueGold')}G/{s.get('blueCs')}刀{b_cs_split}/Lv{s.get('blueLevel')}",
                    "red": f"{s.get('redGold')}G/{s.get('redCs')}刀{r_cs_split}/Lv{s.get('redLevel')}",
                }
            )
        m_out: dict[str, Any] = {
            "lane": position_zh(lm.get("position")) or lm.get("position"),
            "blue": compact_player_tag(lm.get("blue")),
            "red": compact_player_tag(lm.get("red")),
            "earlyKD": f"蓝{lm.get('blueKillsEarly', 0)}杀{lm.get('blueDeathsEarly', 0)}死 vs 红{lm.get('redKillsEarly', 0)}杀{lm.get('redDeathsEarly', 0)}死",
            "verdict": lm.get("verdict") or "",
            "checkpoints": snaps,
        }
        if lm.get("blueLv6MmSs") or lm.get("redLv6MmSs"):
            m_out["lv6Time"] = f"蓝{lm.get('blueLv6MmSs') or '-'} / 红{lm.get('redLv6MmSs') or '-'}"
        matchups.append(m_out)

    plates = d.get("turretPlates") or {}
    takers = [
        f"{_fmt_actor(t.get('name'), t.get('championId'), t.get('championName'), team_id=t.get('team'))}×{t.get('plates')}"
        for t in (plates.get("topTakers") or [])[:4]
        if isinstance(t, dict)
    ]

    out: dict[str, Any] = {
        "hasRichEvents": bool(d.get("hasRichEvents")),
        "isSummonersRift": bool(d.get("isSummonersRift")),
        "checkpoints": d.get("checkpoints") or [],
        "teamGoldDiffAt14Blue": d.get("teamGoldDiffAt14"),
        "firstBlood": fb_out,
        "soloKillsBefore14m": solos,
        "turretPlates": {
            "blue": int(plates.get("blueTotal") or 0),
            "red": int(plates.get("redTotal") or 0),
            "blueByLane": plates.get("blueByLane") or {},
            "redByLane": plates.get("redByLane") or {},
            "topTakers": takers,
        },
        "laneMatchups": matchups,
    }
    if not d.get("isSummonersRift") and d.get("earlyStandings"):
        out["earlyStandings"] = [
            {
                "player": compact_player_tag(st.get("player"), include_team=True),
                "gold": st.get("goldAtLatest"),
                "cs": st.get("csAtLatest"),
                "dmg": st.get("damageAtLatest"),
                "lv": st.get("levelAtLatest"),
            }
            for st in (d.get("earlyStandings") or [])[:10]
            if isinstance(st, dict)
        ]
    if match_info:
        out["match"] = _compact_match_header(match_info)
    return out


def format_objectives_slice(
    data: dict[str, Any],
    match_info: dict[str, Any] | None = None,
    *,
    single_fight: bool = False,
) -> dict[str, Any]:
    """Compact zh-CN objective fight clusters (±45s kills, pre-60s vision, unspent gold, first death, post-60s towers).

    Automatically applies progressive compaction when returning >4 unfiltered fights so
    uncontested 0-kill objectives stay 1-line and never blow up LLM token budgets.
    """
    d = data or {}
    raw_fights = [f for f in (d.get("fights") or []) if isinstance(f, dict)]
    compact_uncontested = (not single_fight) and len(raw_fights) > 4

    fights_out = []
    for f in raw_fights:
        contested = bool(f.get("contested"))
        is_compact = compact_uncontested and not contested

        vis = f.get("preFightVision") or {}
        vis_total = (
            int(vis.get("blueWardsPlaced") or 0)
            + int(vis.get("redWardsPlaced") or 0)
            + int(vis.get("blueWardsKilled") or 0)
            + int(vis.get("redWardsKilled") or 0)
        )
        post_struct = [
            f"{ps.get('mmSs')} {team_zh(ps.get('team'))}推掉{ps.get('label')}"
            for ps in (f.get("postFightStructures") or [])
            if isinstance(ps, dict)
        ]

        f_obj: dict[str, Any] = {
            "id": f.get("fightIndex"),
            "time": f.get("mmSs"),
            "objective": f.get("objectiveLabel"),
            "securedBy": team_zh(f.get("securedByTeam")),
            "contested": contested,
        }
        if not is_compact or int(f.get("killsBlue") or 0) + int(f.get("killsRed") or 0) > 0:
            f_obj["kills"] = f"蓝{f.get('killsBlue', 0)}-红{f.get('killsRed', 0)}"
        if not is_compact or abs(int(f.get("goldSwingBlue") or 0)) >= 500:
            f_obj["goldSwingBlue"] = int(f.get("goldSwingBlue") or 0)
        has_rich = bool(d.get("hasRichEvents"))
        if not is_compact:
            f_obj["window"] = f"{f.get('windowStartMmSs')}-{f.get('windowEndMmSs')}"
            b_items = int(f.get("blueCompletedItems") or 0)
            r_items = int(f.get("redCompletedItems") or 0)
            if has_rich or (b_items + r_items) > 0:
                f_obj["preFightCompletedItems"] = f"蓝{b_items}-红{r_items}"
            f_obj["summary"] = _localize_embedded_anon(f.get("summary") or "")
            if vis_total > 0 or single_fight:
                f_obj["pre60sVision"] = (
                    f"蓝方插{vis.get('blueWardsPlaced', 0)}(真眼{vis.get('blueControlWards', 0)})/排{vis.get('blueWardsKilled', 0)} | "
                    f"红方插{vis.get('redWardsPlaced', 0)}(真眼{vis.get('redControlWards', 0)})/排{vis.get('redWardsKilled', 0)}"
                )
        if f.get("securedByPlayer") and not is_compact:
            f_obj["securedByPlayer"] = compact_player_tag(f.get("securedByPlayer"))
        if f.get("splitNote"):
            f_obj["splitNote"] = f["splitNote"]
        if f.get("zone") and not is_compact:
            f_obj["zone"] = f["zone"]

        if not is_compact:
            unspent = [
                f"{_fmt_actor(u.get('name'), u.get('championId'), u.get('championName'), team_id=u.get('team'))} {u.get('currentGold')}G未花"
                for u in (f.get("preFightUnspentGold") or [])
                if isinstance(u, dict)
            ]
            spikes = [
                f"{s.get('mmSs')} {_fmt_actor(s.get('name'), s.get('championId'), s.get('championName'), team_id=s.get('team'))}做出「{item_zh(s.get('itemId'))}」"
                for s in (f.get("preFightItemSpikes") or [])
                if isinstance(s, dict)
            ]
            if unspent:
                f_obj["unspentGoldWarnings"] = unspent
            if spikes:
                f_obj["preFightItemSpikes"] = spikes
            fd = _compact_first_death(f.get("firstDeath"))
            if fd:
                f_obj["firstDeath"] = fd
            if f.get("multiKills"):
                f_obj["multiKills"] = [_localize_embedded_anon(mk) for mk in f["multiKills"]]
            if single_fight and f.get("killSequence"):
                f_obj["killFeed"] = [
                    f"{k.get('mmSs')} {_fmt_actor(k.get('killerName'), k.get('killerChampionId')) if k.get('killerPid') else '防御塔/野怪'}→{_fmt_actor(k.get('victimName'), k.get('victimChampionId'))}"
                    for k in (f.get("killSequence") or [])[:10]
                    if isinstance(k, dict)
                ]
        if post_struct:
            f_obj["post60sStructures"] = post_struct
        fights_out.append(f_obj)

    major_tfs = []
    for tf in d.get("majorTeamfights") or []:
        if not isinstance(tf, dict):
            continue
        t_obj: dict[str, Any] = {
            "window": f"{tf.get('startMmSs')}-{tf.get('endMmSs')}",
            "zone": tf.get("zone") or "",
            "kills": f"蓝{tf.get('killsBlue', 0)}-红{tf.get('killsRed', 0)}",
            "goldSwingBlue": int(tf.get("goldSwingBlue") or 0),
        }
        fd = _compact_first_death(tf.get("firstDeath"))
        if fd:
            t_obj["firstDeath"] = fd
        ps = [
            f"{p.get('mmSs')} {team_zh(p.get('team'))}推掉{p.get('label')}"
            for p in (tf.get("postFightStructures") or [])
            if isinstance(p, dict)
        ]
        if ps:
            t_obj["post60sStructures"] = ps
        major_tfs.append(t_obj)

    out: dict[str, Any] = {
        "hasRichEvents": bool(d.get("hasRichEvents")),
        "totalObjectiveFights": int(d.get("totalFights") or len(fights_out)),
        "contestedFights": int(d.get("contestedFights") or 0),
        "fights": fights_out,
    }
    if major_tfs:
        out["nonObjectiveMajorTeamfights"] = major_tfs
    if match_info:
        out["match"] = _compact_match_header(match_info)
    return out


def format_turning_points_slice(data: dict[str, Any], match_info: dict[str, Any] | None = None) -> dict[str, Any]:
    """Compact zh-CN Top-3 gold turning points slice."""
    d = data or {}
    tps = []
    for tp in d.get("turningPoints") or []:
        if not isinstance(tp, dict):
            continue
        item: dict[str, Any] = {
            "rank": tp.get("rank"),
            "window": f"{tp.get('startMmSs')}-{tp.get('endMmSs')}",
            "goldBeforeBlue": int(tp.get("goldDiffBefore") or 0),
            "goldAfterBlue": int(tp.get("goldDiffAfter") or 0),
            "goldSwingBlue": int(tp.get("goldSwingBlue") or 0),
            "beneficiary": team_zh(tp.get("beneficiaryTeam")),
            "kills": f"蓝{tp.get('killsBlue', 0)}-红{tp.get('killsRed', 0)}",
            "summary": tp.get("summary") or "",
        }
        if tp.get("objectives"):
            item["objectives"] = tp["objectives"]
        if tp.get("buildings"):
            item["buildings"] = tp["buildings"]
        if tp.get("shutdowns"):
            item["shutdowns"] = [
                f"{sd.get('mmSs')} {_localize_embedded_anon(sd.get('killerName'))}终结{_localize_embedded_anon(sd.get('victimName'))}(+{sd.get('shutdownBounty')}G)"
                for sd in tp["shutdowns"]
                if isinstance(sd, dict)
            ]
        fd = _compact_first_death(tp.get("firstDeath"))
        if fd:
            item["firstDeath"] = fd
        tps.append(item)

    out: dict[str, Any] = {
        "hasRichEvents": bool(d.get("hasRichEvents")),
        "duration": d.get("durationMmSs"),
        "turningPointsTop3": tps,
    }
    if match_info:
        out["match"] = _compact_match_header(match_info)
    return out


def format_player_pacing_slice(data: dict[str, Any], match_info: dict[str, Any] | None = None) -> dict[str, Any]:
    """Compact zh-CN player pacing, build order, vision rhythm, and death diagnosis slice."""
    d = data or {}
    items = []
    for it in d.get("itemTimings") or []:
        if not isinstance(it, dict):
            continue
        entry: dict[str, Any] = {
            "time": it.get("mmSs"),
            "item": item_zh(it.get("itemId")),
            "type": _ITEM_CATEGORY_ZH.get(str(it.get("category") or ""), str(it.get("category") or "")),
        }
        if it.get("deltaFromPrevSec") is not None:
            entry["gapSec"] = int(it["deltaFromPrevSec"])
        items.append(entry)

    levels = []
    for lv in d.get("levelMilestones") or []:
        if not isinstance(lv, dict):
            continue
        row: dict[str, Any] = {
            "level": lv.get("level"),
            "time": lv.get("mmSs"),
        }
        if lv.get("opponentMmSs"):
            row["opponentTime"] = lv["opponentMmSs"]
        if lv.get("diffVsOpponentSec") is not None:
            diff = int(lv["diffVsOpponentSec"])
            row["vsOpponent"] = f"快{abs(diff)}秒" if diff < 0 else (f"慢{diff}秒" if diff > 0 else "同步")
        levels.append(row)

    has_rich = bool(d.get("hasRichEvents"))
    checkpoints = []
    for cp in d.get("economyCheckpoints") or []:
        if not isinstance(cp, dict):
            continue
        lane_cs = int(cp.get("laneCs") or 0)
        jg_cs = int(cp.get("jungleCs") or 0)
        cs_text = (
            f"{cp.get('cs')}(线{lane_cs}+野{jg_cs}, {cp.get('csPerMin')}/m)"
            if (lane_cs + jg_cs) > 0
            else f"{cp.get('cs')}({cp.get('csPerMin')}/m)"
        )
        c_row: dict[str, Any] = {
            "min": cp.get("minute"),
            "gold": cp.get("totalGold"),
            "cs": cs_text,
            "lv": cp.get("level"),
            "dmg": cp.get("damageToChamps"),
            "taken": cp.get("damageTaken"),
        }
        unspent_val = int(cp.get("currentGold") or 0)
        if has_rich or unspent_val > 0:
            c_row["unspent"] = unspent_val
        if cp.get("goldDiffVsOpponent") is not None:
            c_row["vsOppGold"] = int(cp["goldDiffVsOpponent"])
        if cp.get("csDiffVsOpponent") is not None:
            c_row["vsOppCs"] = int(cp["csDiffVsOpponent"])
        checkpoints.append(c_row)

    deaths = []
    for dt in d.get("deathsBreakdown") or []:
        if not isinstance(dt, dict):
            continue
        d_row: dict[str, Any] = {
            "idx": dt.get("index"),
            "time": dt.get("mmSs"),
            "zone": dt.get("zone") or "",
            "killer": compact_player_tag(dt.get("killer")),
            "assists": int(dt.get("assistsCount") or 0),
            "soloDeath": bool(dt.get("soloDeath")),
        }
        if dt.get("shutdownGiven"):
            d_row["shutdownGiven"] = int(dt["shutdownGiven"])
        if dt.get("unspentGoldAtDeath") and int(dt["unspentGoldAtDeath"]) >= 1000:
            d_row["unspentGold"] = int(dt["unspentGoldAtDeath"])
        if dt.get("nearObjective"):
            d_row["nearObjective"] = dt["nearObjective"]
        srcs = compact_damage_sources(dt.get("topDamageSources"))
        if srcs:
            d_row["topDamageSources"] = srcs
        deaths.append(d_row)

    out: dict[str, Any] = {
        "hasRichEvents": bool(d.get("hasRichEvents")),
        "player": compact_player_tag(d.get("player"), include_team=True),
        "opponent": compact_player_tag(d.get("opponent")) if d.get("opponent") else None,
        "firstCoreItemTime": d.get("firstCoreItemMmSs"),
        "controlWardsBought": int(d.get("controlWardsBought") or 0),
        "itemBuildOrder": items,
        "levelMilestones": levels,
        "vision": {
            "totalScore": int(d.get("totalVisionScore") or 0),
            "preObjectiveActions": int(d.get("preObjectiveVisionActions") or 0),
            "byPhase": d.get("visionByPhase") or [],
        },
        "economyCheckpoints": checkpoints,
        "unspentGoldAlerts": [
            f"{a.get('mmSs')} 身上积压 {a.get('currentGold')}G"
            for a in (d.get("unspentGoldAlerts") or [])
            if isinstance(a, dict)
        ],
        "deathsDiagnosis": deaths,
        "keyPlays": [
            f"{kp.get('mmSs')} [{kp.get('kind')}] {_localize_embedded_anon(kp.get('detail'))}"
            for kp in (d.get("keyPlays") or [])
            if isinstance(kp, dict)
        ],
    }
    if match_info:
        out["match"] = _compact_match_header(match_info)
    return out
