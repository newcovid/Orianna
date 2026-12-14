"""Orianna v2.0 AstrBot plugin for 小乐机器人 (and self-hosted AstrBot v4.x)."""
from __future__ import annotations

import asyncio
import json
import logging
import os
import tempfile
import time
from datetime import datetime
from pathlib import Path
from typing import Any
from urllib.parse import quote
from zoneinfo import ZoneInfo

import aiohttp
from astrbot.api.event import AstrMessageEvent, MessageChain, filter
from astrbot.api.star import Context, Star, StarTools, register

try:
    from astrbot.api.message_components import Image as AstrImage
    from astrbot.api.message_components import Plain as AstrPlain
except ImportError:
    AstrImage = None
    AstrPlain = None

try:
    from data.bot_services.scope import GroupScope as _BotGroupScope
except Exception:
    _BotGroupScope = None

from .card_renderer import (
    CardRenderer,
    render_match_review_html,
    render_recent_matches_html,
    render_synergy_html,
    render_weekly_digest_html,
)

logger = logging.getLogger(__name__)

_SHANGHAI = ZoneInfo("Asia/Shanghai")
_PENDING_TTL_SECS = 120.0
_MAX_CARDS_PER_TURN = 2
_DEFAULT_GROUP_CFG: dict[str, Any] = {
    "enabled": True,
    "squad_broadcast": True,
    "weekly_digest": True,
    "min_squad_members": 2,
    "card_theme": "dark",
}

_on_decorating_result = getattr(filter, "on_decorating_result", None) or (lambda **k: lambda f: f)
_after_message_sent = getattr(filter, "after_message_sent", None) or (lambda **k: lambda f: f)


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


@register(
    "orianna",
    "Orianna contributors",
    "连接自托管 Orianna Hub，提供 QQ 群 LOL 10人战绩复盘图卡、开黑羁绊、AI 插件工坊与车队播报",
    "2.0.0",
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
        self.card_timeout = float(self.config.get("card_render_timeout") or 6.0)

        self.scope = _BotGroupScope(context, self.config, "orianna") if _BotGroupScope else None
        self.data_dir = Path(StarTools.get_data_dir("orianna"))
        self.data_dir.mkdir(parents=True, exist_ok=True)

        self.renderer = CardRenderer()
        self._http: aiohttp.ClientSession | None = None
        self._pending_cards: dict[Any, tuple[float, list[str]]] = {}
        self._bg_tasks: list[asyncio.Task] = []

        if self.bot_token:
            try:
                loop = asyncio.get_running_loop()
                self._bg_tasks.append(loop.create_task(self._squad_broadcast_loop()))
                self._bg_tasks.append(loop.create_task(self._weekly_digest_loop()))
            except RuntimeError:
                pass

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

    def _read_group_cfg(self, group_id: str) -> dict[str, Any]:
        cfg = dict(_DEFAULT_GROUP_CFG)
        path = self.data_dir / "orianna_groups.json"
        if path.is_file():
            try:
                raw = json.loads(path.read_text(encoding="utf-8"))
                if isinstance(raw, dict):
                    g = raw.get(group_id) or raw.get("groups", {}).get(group_id)
                    if isinstance(g, dict):
                        cfg.update(g)
            except Exception as exc:
                logger.warning("Failed reading orianna_groups.json: %s", exc)
        return cfg

    def _check_event_enabled(self, event: AstrMessageEvent) -> tuple[str | None, dict[str, Any], str | None]:
        gid = _get_group_id(event)
        if not gid:
            return None, _DEFAULT_GROUP_CFG, "Orianna 战绩服务仅支持在群聊中使用。"
        if not self._group_allowed(event):
            return None, _DEFAULT_GROUP_CFG, "当前群聊未在 Orianna 白名单范围内。"
        gcfg = self._read_group_cfg(gid)
        if not gcfg.get("enabled", True):
            return None, gcfg, "本群已关闭 Orianna 英雄联盟功能。"
        if not self.bot_token:
            return None, gcfg, "插件尚未配置 Orianna Hub 的 bot_token。"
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
                raise RuntimeError(f"Hub HTTP {resp.status}: {msg}")
            return data if isinstance(data, dict) else {"data": data}

    async def _resolve_target_openid(
        self,
        event: AstrMessageEvent,
        group_id: str,
        target: str = "",
    ) -> tuple[str | None, str | None]:
        """Resolves target string (empty/'me'/QQ OpenID/Riot gameName) -> (qq_openid, puuid)."""
        clean = (target or "").strip().lstrip("@")
        sender = _get_sender_id(event)
        if not clean or clean.lower() in {"me", "self", "我", "自己", "本人"}:
            return sender, None

        # Match against authorized group members first
        try:
            res = await self._hub_request("GET", f"/api/v1/bot/group/{quote(group_id)}/members")
            members = res.get("members") or []
            lower = clean.lower()
            for m in members:
                if str(m.get("qqOpenid") or "") == clean:
                    return clean, m.get("puuid")
            for m in members:
                gname = str(m.get("gameName") or "").lower()
                full = f"{gname}#{str(m.get('tagLine') or '').lower()}"
                if lower == gname or lower == full or (gname and lower in gname):
                    return m.get("qqOpenid"), m.get("puuid")
        except Exception as exc:
            logger.debug("Member lookup failed: %s", exc)

        return clean, None

    # ------------------------------------------------------------------
    # Bento PNG card attachment lifecycle (mirrors state_of_me)
    # ------------------------------------------------------------------

    def _prune_pending(self) -> None:
        now = time.monotonic()
        expired = [k for k, (ts, _) in self._pending_cards.items() if now - ts > _PENDING_TTL_SECS]
        for k in expired:
            _, paths = self._pending_cards.pop(k, (0.0, []))
            for p in paths:
                try:
                    os.unlink(p)
                except OSError:
                    pass

    async def _queue_card_for_event(self, event: AstrMessageEvent, html_doc: str) -> bool:
        if AstrImage is None:
            return False
        png = await self.renderer.render_png(html_doc, star=self, timeout=self.card_timeout)
        if not png:
            return False
        fd, tmp_path = tempfile.mkstemp(prefix="orianna_card_", suffix=".png")
        try:
            with os.fdopen(fd, "wb") as f:
                f.write(png)
        except Exception:
            try:
                os.unlink(tmp_path)
            except OSError:
                pass
            return False

        self._prune_pending()
        key = _event_key(event)
        _, existing = self._pending_cards.get(key, (time.monotonic(), []))
        if len(existing) < _MAX_CARDS_PER_TURN:
            existing.append(tmp_path)
            self._pending_cards[key] = (time.monotonic(), existing)
            return True
        try:
            os.unlink(tmp_path)
        except OSError:
            pass
        return False

    @_on_decorating_result()
    async def on_decorating_result(self, event: AstrMessageEvent) -> None:
        self._prune_pending()
        key = _event_key(event)
        entry = self._pending_cards.get(key)
        if not entry or AstrImage is None:
            return
        result = event.get_result()
        if result is None or not hasattr(result, "chain"):
            return
        _, paths = entry
        for path in paths:
            if os.path.isfile(path):
                result.chain.append(AstrImage.fromFileSystem(path))

    @_after_message_sent()
    async def after_message_sent(self, event: AstrMessageEvent) -> None:
        key = _event_key(event)
        entry = self._pending_cards.pop(key, None)
        if not entry:
            return
        _, paths = entry
        for path in paths:
            try:
                os.unlink(path)
            except OSError:
                pass

    # ------------------------------------------------------------------
    # LLM Tools for @小乐 natural-language invocation
    # ------------------------------------------------------------------

    @filter.llm_tool(name="lol_recent_matches")
    async def lol_recent_matches(
        self,
        event: AstrMessageEvent,
        target: str = "",
        queue_id: int = 0,
        count: int = 10,
    ) -> str:
        """查询本群已授权成员的英雄联盟近期战绩，并自动附带 2x 高清 Bento 战绩图卡。

        Args:
            target(string): 目标玩家，留空表示提问者本人，也可填 QQ OpenID 或已绑定的 Riot 游戏名。
            queue_id(number): 可选游戏模式筛选（420单双排/440灵活/450大乱斗/1700斗魂/2400海克斯乱斗），0表示全部。
            count(number): 查询最近场次数量（默认 10，最多 20）。
        """
        gid, gcfg, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)

        qq_openid, puuid = await self._resolve_target_openid(event, gid, target)
        params: dict[str, Any] = {"count": max(1, min(20, int(count or 10))), "createShare": "true"}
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

        card_html = render_recent_matches_html(data, theme=str(gcfg.get("card_theme", "dark")))
        attached = await self._queue_card_for_event(event, card_html)

        compact_matches = [
            {
                "platformId": m.get("platform_id"),
                "gameId": m.get("game_id"),
                "champion": m.get("champion_name"),
                "queueId": m.get("queue_id"),
                "win": m.get("win"),
                "kda": f"{int(m.get('kills', 0))}/{int(m.get('deaths', 0))}/{int(m.get('assists', 0))}",
                "damage": int(m.get("total_damage_dealt_to_champions", 0)),
                "durationSec": int(m.get("game_duration", 0)),
            }
            for m in (data.get("matches") or [])[:10]
        ]

        return json.dumps(
            {
                "cardAttached": attached,
                "hint": "战绩 Bento 图卡已附带，请用简短锐评总结 2-3 句，并附上链接供查看完整 10 人交互面板。",
                "player": data.get("player", {}).get("gameName"),
                "summary": data.get("summary"),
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
    ) -> str:
        """获取一场英雄联盟对局的 10 人完整战报与时间线关键转折数据，附带 10 人复盘图卡和 /s/ 分享链接。

        Args:
            platform_id(string): 大区平台 ID（如 TENCENT_HN1）；若留空则自动取 target 最近一局。
            game_id(number): 对局 ID；若为 0 则自动取 target 最近一局。
            target(string): 当未指定 game_id 时，用于定位哪位群友的最近一局（留空代表提问者本人）。
        """
        gid, gcfg, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)

        pid = (platform_id or "").strip()
        gm_id = int(game_id or 0)

        if not pid or gm_id <= 0:
            qq_openid, puuid = await self._resolve_target_openid(event, gid, target)
            qparams: dict[str, Any] = {"count": 1, "createShare": "false"}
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
            first = (rec.get("matches") or [None])[0]
            if not first:
                return json.dumps({"error": "暂未找到该成员的对局记录"}, ensure_ascii=False)
            pid = str(first.get("platform_id") or "")
            gm_id = int(first.get("game_id") or 0)

        try:
            data = await self._hub_request(
                "GET", f"/api/v1/bot/group/{quote(gid)}/match/{quote(pid)}/{gm_id}"
            )
        except Exception as exc:
            return json.dumps({"error": str(exc)}, ensure_ascii=False)

        card_html = render_match_review_html(data, theme=str(gcfg.get("card_theme", "dark")))
        attached = await self._queue_card_for_event(event, card_html)

        detail = data.get("detail") or {}
        tl = detail.get("timeline") or {}
        frames = tl.get("frames") or []
        timeline_summary = None
        if frames:
            diffs = [(f.get("minute"), f.get("gold_diff_blue")) for f in frames]
            timeline_summary = {
                "minutes": len(frames),
                "maxBlueLead": max(diffs, key=lambda x: x[1]),
                "maxRedLead": min(diffs, key=lambda x: x[1]),
                "keyEventsCount": len(tl.get("key_events") or []),
            }

        return json.dumps(
            {
                "cardAttached": attached,
                "hint": "10人复盘图卡已附带。请基于真实 KDA、伤害、经济、视野与时间线波折给出锐评复盘，未授权路人勿猜测真实身份。",
                "matchInfo": detail.get("match_info"),
                "groupMembers": data.get("groupMembers"),
                "timelineSummary": timeline_summary,
                "shareUrl": data.get("shareUrl"),
            },
            ensure_ascii=False,
        )

    @filter.llm_tool(name="lol_squad_synergy")
    async def lol_squad_synergy(
        self,
        event: AstrMessageEvent,
        target: str = "",
        limit_games: int = 100,
    ) -> str:
        """查询某位群友与本群其他已授权群友的开黑同队胜率与 KDA 羁绊榜（附带 Bento 榜单图卡）。

        Args:
            target(string): 目标群友，留空表示提问者本人。
            limit_games(number): 统计最近多少场对局（默认 100）。
        """
        gid, gcfg, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)

        qq_openid, _ = await self._resolve_target_openid(event, gid, target)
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

        card_html = render_synergy_html(data, theme=str(gcfg.get("card_theme", "dark")))
        attached = await self._queue_card_for_event(event, card_html)
        data["cardAttached"] = attached
        return json.dumps(data, ensure_ascii=False)

    @filter.llm_tool(name="lol_compare_players")
    async def lol_compare_players(
        self,
        event: AstrMessageEvent,
        targets: str = "all",
        queue_id: int = 0,
        limit: int = 20,
    ) -> str:
        """横向多维对比多位本群已授权群友的英雄联盟数据（胜率/KDA/分均伤/分均经济/视野/参团），并生成可交互雷达对比链接。

        Args:
            targets(string): 逗号分隔的群友名字或 QQ OpenID；填 'all' 对比本群所有已授权成员。
            queue_id(number): 可选模式筛选（0为全部）。
            limit(number): 每位玩家采样最近场次（默认 20）。
        """
        gid, _, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)

        try:
            members_res = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/members")
            members = members_res.get("members") or []
        except Exception as exc:
            return json.dumps({"error": str(exc)}, ensure_ascii=False)

        openids: list[str] = []
        if not targets or targets.strip().lower() == "all":
            openids = [m["qqOpenid"] for m in members if m.get("qqOpenid")][:8]
        else:
            for item in targets.split(","):
                qq, _ = await self._resolve_target_openid(event, gid, item.strip())
                if qq and qq not in openids:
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

        return json.dumps(data, ensure_ascii=False)

    @filter.llm_tool(name="lol_craft_plugin")
    async def lol_craft_plugin(
        self,
        event: AstrMessageEvent,
        plugin_json: str,
        preview_target: str = "",
    ) -> str:
        """闭环编译、安全校验并干跑一个 Orianna 图表插件 JSON 配置；校验通过后返回真实预览数据与 /s/ 交互图表链接（含一键复制 JSON）。若校验失败会返回精确 errors 供自动修正重试。

        Args:
            plugin_json(string): 符合 Orianna PluginConfig 规范的完整 JSON 字符串（包含 manifest, layout, dataQuery, visualization）。
            preview_target(string): 用于干跑预览的本群成员（留空默认提问者本人）。
        """
        gid, _, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)

        try:
            cfg = json.loads(plugin_json) if isinstance(plugin_json, str) else plugin_json
        except json.JSONDecodeError as exc:
            return json.dumps({"valid": False, "errors": [f"JSON 解析错误: {exc}"]}, ensure_ascii=False)

        qq_openid, _ = await self._resolve_target_openid(event, gid, preview_target)
        try:
            data = await self._hub_request(
                "POST",
                f"/api/v1/bot/group/{quote(gid)}/craft-plugin",
                json_body={"qqOpenid": qq_openid, "config": cfg},
            )
        except Exception as exc:
            return json.dumps({"valid": False, "errors": [str(exc)]}, ensure_ascii=False)

        return json.dumps(data, ensure_ascii=False)

    @filter.llm_tool(name="lol_live_status")
    async def lol_live_status(self, event: AstrMessageEvent) -> str:
        """查看当前本群有哪些已授权成员正在进行英雄联盟对局（由桌面端 Live Client 心跳上报）。"""
        gid, _, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)
        try:
            data = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/live")
            return json.dumps(data, ensure_ascii=False)
        except Exception as exc:
            return json.dumps({"error": str(exc)}, ensure_ascii=False)

    @filter.llm_tool(name="lol_bind_account")
    async def lol_bind_account(
        self,
        event: AstrMessageEvent,
        riot_id: str,
        puuid: str = "",
    ) -> str:
        """帮助发言人将本人的 QQ 账号与英雄联盟 Riot ID（如 玩家名#12345）在本群完成绑定并默认开启本群战绩共享。

        Args:
            riot_id(string): 玩家的 Riot ID，格式为 游戏名#标签（如 Faker#KR1）。
            puuid(string): 可选精确 PUUID（通常留空，由 Hub 自动从已入库战绩中匹配）。
        """
        gid, _, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)
        name, tag = _parse_riot_id(riot_id)
        if not name:
            return json.dumps({"error": "请提供有效的 Riot ID，例如 玩家名#标签"}, ensure_ascii=False)

        try:
            data = await self._hub_request(
                "POST",
                "/api/v1/bot/bind",
                json_body={
                    "groupId": gid,
                    "qqOpenid": _get_sender_id(event),
                    "gameName": name,
                    "tagLine": tag,
                    "puuid": puuid.strip() or None,
                    "shareToGroup": True,
                },
            )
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
            action(string): 'on' 开启本群共享，'off' 关闭本群共享，'unbind' 彻底解绑本群记录。
        """
        gid, _, err = self._check_event_enabled(event)
        if err or not gid:
            return json.dumps({"error": err}, ensure_ascii=False)
        act = (action or "off").strip().lower()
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
    # Direct slash command `/lol`
    # ------------------------------------------------------------------

    @filter.command("lol")
    async def cmd_lol(self, event: AstrMessageEvent):
        """Orianna LOL 快捷指令: /lol [bind|privacy|recent|synergy|live|weekly|members]"""
        gid, gcfg, err = self._check_event_enabled(event)
        if err or not gid:
            yield event.plain_result(err or "当前不可用")
            return

        raw_msg = (event.message_str or "").strip()
        parts = raw_msg.split()
        sub = parts[1].lower() if len(parts) >= 2 else "help"
        arg = " ".join(parts[2:]).strip() if len(parts) >= 3 else ""
        theme = str(gcfg.get("card_theme", "dark"))

        if sub in {"help", "h", "?"}:
            yield event.plain_result(
                "Orianna LOL 指令一览：\n"
                "/lol bind <游戏名#标签> — 认领并绑定本群 Riot ID\n"
                "/lol privacy <on|off|unbind> — 控制本群战绩共享权限\n"
                "/lol recent [玩家名] — 查看近期战绩 Bento 图卡\n"
                "/lol synergy [玩家名] — 查看群内开黑羁绊榜\n"
                "/lol live — 查看当前正在开黑的群友\n"
                "/lol weekly — 查看本群近 7 日周报\n"
                "/lol members — 查看本群已授权成员列表\n"
                "提示：也可以直接 @我 让我复盘某局、锐评队友或生成自定义数据图表插件！"
            )
            return

        if sub == "bind":
            if not arg:
                yield event.plain_result("用法：/lol bind 玩家名#标签")
                return
            name, tag = _parse_riot_id(arg)
            try:
                res = await self._hub_request(
                    "POST",
                    "/api/v1/bot/bind",
                    json_body={
                        "groupId": gid,
                        "qqOpenid": _get_sender_id(event),
                        "gameName": name,
                        "tagLine": tag,
                        "shareToGroup": True,
                    },
                )
                b = res.get("binding") or {}
                yield event.plain_result(
                    f"绑定成功：{b.get('gameName')}#{b.get('tagLine')}（已开启本群战绩共享，可随时发送 /lol privacy off 关闭）。"
                )
            except Exception as exc:
                yield event.plain_result(f"绑定失败：{exc}")
            return

        if sub == "privacy":
            act = arg.lower() if arg else "off"
            if act not in {"on", "off", "unbind"}:
                yield event.plain_result("用法：/lol privacy on | off | unbind")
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
                    "unbind": "已解除你在本群的 Riot ID 绑定。",
                }
                yield event.plain_result(tips[act])
            except Exception as exc:
                yield event.plain_result(f"设置失败：{exc}")
            return

        if sub == "recent":
            qq_openid, puuid = await self._resolve_target_openid(event, gid, arg)
            params: dict[str, Any] = {"count": 10, "createShare": "true"}
            if puuid:
                params["puuid"] = puuid
            else:
                params["qqOpenid"] = qq_openid or _get_sender_id(event)
            try:
                data = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/recent", params=params)
                if data.get("status") != "available":
                    yield event.plain_result(str(data.get("detail") or "暂无权限或未绑定"))
                    return
                await self._queue_card_for_event(event, render_recent_matches_html(data, theme=theme))
                s = data.get("summary") or {}
                url = data.get("latestMatchShareUrl")
                msg = (
                    f"{data.get('player', {}).get('gameName')} 近 {s.get('sampleSize', 0)} 场："
                    f"{s.get('wins', 0)}胜{s.get('losses', 0)}负（胜率 {round(float(s.get('winRate', 0)) * 100, 1)}%），"
                    f"场均 KDA {s.get('avgKda', 0)}。"
                )
                if url:
                    msg += f"\n最新一局 10 人详情：{url}"
                yield event.plain_result(msg)
            except Exception as exc:
                yield event.plain_result(f"查询失败：{exc}")
            return

        if sub == "synergy":
            qq_openid, _ = await self._resolve_target_openid(event, gid, arg)
            try:
                data = await self._hub_request(
                    "GET",
                    f"/api/v1/bot/group/{quote(gid)}/synergy",
                    params={"qqOpenid": qq_openid or _get_sender_id(event)},
                )
                if data.get("status") != "available":
                    yield event.plain_result(str(data.get("detail") or "暂无记录"))
                    return
                await self._queue_card_for_event(event, render_synergy_html(data, theme=theme))
                yield event.plain_result(f"已生成 {data.get('player', {}).get('gameName')} 的本群开黑羁绊榜。")
            except Exception as exc:
                yield event.plain_result(f"查询失败：{exc}")
            return

        if sub == "live":
            try:
                data = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/live")
                active = data.get("active") or []
                if not active:
                    yield event.plain_result("当前本群暂无已上报的对局中群友。")
                    return
                lines = [
                    f"• {a.get('gameName')}：{a.get('championName') or '未知英雄'} "
                    f"({a.get('kills', 0)}/{a.get('deaths', 0)}/{a.get('assists', 0)}, {int(a.get('gameTimeSec', 0)) // 60}m)"
                    for a in active
                ]
                yield event.plain_result("当前正在对局中的群友：\n" + "\n".join(lines))
            except Exception as exc:
                yield event.plain_result(f"查询失败：{exc}")
            return

        if sub == "weekly":
            try:
                data = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/weekly", params={"days": 7})
                await self._queue_card_for_event(event, render_weekly_digest_html(data, theme=theme))
                yield event.plain_result(f"本群近 7 日英雄联盟周报已生成（共 {len(data.get('players') or [])} 位活跃群友）。")
            except Exception as exc:
                yield event.plain_result(f"获取周报失败：{exc}")
            return

        if sub == "members":
            try:
                data = await self._hub_request("GET", f"/api/v1/bot/group/{quote(gid)}/members")
                members = data.get("members") or []
                if not members:
                    yield event.plain_result("本群暂无已绑定且开启共享的召唤师。发送 /lol bind 游戏名#标签 即可加入。")
                    return
                lines = [f"• {m.get('gameName')}#{m.get('tagLine')}" for m in members]
                yield event.plain_result("本群已授权共享战绩的成员：\n" + "\n".join(lines))
            except Exception as exc:
                yield event.plain_result(f"查询失败：{exc}")
            return

        yield event.plain_result("未知子命令，请发送 /lol help 查看可用指令。")

    # ------------------------------------------------------------------
    # Low-frequency proactive pushers (debounced squad broadcast + weekly)
    # ------------------------------------------------------------------

    async def _push_to_group(self, group_id: str, text: str, html_doc: str | None = None) -> bool:
        parts: list[Any] = []
        tmp_path: str | None = None
        try:
            if html_doc and AstrImage is not None:
                png = await self.renderer.render_png(html_doc, star=self, timeout=self.card_timeout)
                if png:
                    fd, tmp_path = tempfile.mkstemp(prefix="orianna_push_", suffix=".png")
                    with os.fdopen(fd, "wb") as f:
                        f.write(png)
                    parts.append(AstrImage.fromFileSystem(tmp_path))

            if AstrPlain is not None:
                parts.append(AstrPlain(text))

            if self.scope is not None:
                return bool(await self.scope.push(group_id, *parts))

            chain = MessageChain()
            for p in parts:
                chain.chain.append(p)
            await self.context.send_message(f"qq_official:GroupMessage:{group_id}", chain)
            return True
        except Exception as exc:
            logger.warning("Failed pushing Orianna message to group %s: %s", group_id, exc)
            return False
        finally:
            if tmp_path:
                try:
                    os.unlink(tmp_path)
                except OSError:
                    pass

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
                            summary = (
                                f"【车队完赛战报】{names} 刚刚结束了一局开黑（{'胜利' if win else '惜败'}）！\n"
                                f"完整 10 人与时间线复盘：{detail.get('shareUrl', '')}"
                            )
                            html_doc = render_match_review_html(
                                detail, theme=str(gcfg.get("card_theme", "dark"))
                            )
                            await self._push_to_group(gid, summary, html_doc)
                        except Exception as exc:
                            logger.warning("Squad broadcast render/push failed for event %s: %s", ev_id, exc)

                    if ev_id is not None:
                        await self._hub_request("POST", f"/api/v1/bot/events/{ev_id}/ack")
            except asyncio.CancelledError:
                raise
            except Exception as exc:
                logger.debug("Orianna squad poll error: %s", exc)

            await asyncio.sleep(self.poll_interval)

    async def _weekly_digest_loop(self) -> None:
        await asyncio.sleep(30)
        state_file = self.data_dir / "weekly_state.json"
        while True:
            try:
                now = datetime.now(_SHANGHAI)
                # Sunday (weekday == 6) at configured hour
                if now.weekday() == 6 and now.hour == self.weekly_hour:
                    week_key = f"{now.isocalendar().year}-W{now.isocalendar().week:02d}"
                    state: dict[str, str] = {}
                    if state_file.is_file():
                        try:
                            state = json.loads(state_file.read_text(encoding="utf-8"))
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
                            if players:
                                html_doc = render_weekly_digest_html(
                                    data, theme=str(gcfg.get("card_theme", "dark"))
                                )
                                await self._push_to_group(
                                    gid,
                                    f"【本群 LOL 周报】过去 7 天共有 {len(players)} 位授权群友出战，榜单图卡已送达！",
                                    html_doc,
                                )
                            state[gid] = week_key
                            state_file.write_text(json.dumps(state, ensure_ascii=False, indent=2), encoding="utf-8")
                        except Exception as exc:
                            logger.warning("Weekly digest failed for group %s: %s", gid, exc)
            except asyncio.CancelledError:
                raise
            except Exception as exc:
                logger.debug("Weekly digest loop error: %s", exc)

            await asyncio.sleep(600)

    async def terminate(self) -> None:
        for t in self._bg_tasks:
            t.cancel()
        self._bg_tasks.clear()
        await self.renderer.aclose()
        if self._http is not None and not self._http.closed:
            await self._http.close()
            self._http = None
