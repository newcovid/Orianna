"""Unit & integration tests for the Orianna v2.3 AstrBot plugin."""
from __future__ import annotations

import asyncio
import importlib
import json
import sys
import tempfile
import types
import unittest
from pathlib import Path
from typing import Any
from unittest.mock import AsyncMock

# ---------------------------------------------------------------------------
# Lightweight stubs for AstrBot runtime modules so tests run standalone.
# ---------------------------------------------------------------------------

_PLUGIN_ROOT = Path(__file__).resolve().parents[1]
if str(_PLUGIN_ROOT) not in sys.path:
    sys.path.insert(0, str(_PLUGIN_ROOT))


class _FakeTool:
    def __init__(self, name: str, active: bool = True) -> None:
        self.name = name
        self.active = active


class _FakeToolSet:
    def __init__(self, tools: list[_FakeTool] | None = None) -> None:
        self._tools: dict[str, _FakeTool] = {t.name: t for t in (tools or [])}

    def get_tool(self, name: str) -> _FakeTool | None:
        return self._tools.get(name)

    def add_tool(self, tool: _FakeTool) -> None:
        self._tools[tool.name] = tool

    def remove_tool(self, name: str) -> None:
        self._tools.pop(name, None)

    @property
    def names(self) -> set[str]:
        return set(self._tools.keys())


class _FakeProviderRequest:
    def __init__(self, func_tool: _FakeToolSet | None = None, system_prompt: str = "") -> None:
        self.func_tool = func_tool
        self.system_prompt = system_prompt


def _install_astrbot_stubs(temp_data_dir: str) -> None:
    if "astrbot" in sys.modules:
        return

    astrbot = types.ModuleType("astrbot")
    api = types.ModuleType("astrbot.api")
    event_mod = types.ModuleType("astrbot.api.event")
    star_mod = types.ModuleType("astrbot.api.star")
    msg_mod = types.ModuleType("astrbot.api.message_components")
    core_mod = types.ModuleType("astrbot.core")
    core_star_mod = types.ModuleType("astrbot.core.star")
    core_star_star = types.ModuleType("astrbot.core.star.star")
    core_agent = types.ModuleType("astrbot.core.agent")
    core_agent_tool = types.ModuleType("astrbot.core.agent.tool")
    core_provider = types.ModuleType("astrbot.core.provider")
    core_provider_ent = types.ModuleType("astrbot.core.provider.entities")

    class _Filter:
        class CustomFilter:
            def __init__(self, raise_error: bool = False) -> None:
                self.raise_error = raise_error

        @staticmethod
        def llm_tool(name: str = "", **_: Any):
            def _dec(fn):
                fn._llm_tool_name = name
                return fn
            return _dec

        @staticmethod
        def command(*_: Any, **__: Any):
            return lambda fn: fn

        @staticmethod
        def custom_filter(*_: Any, **__: Any):
            return lambda fn: fn

        @staticmethod
        def on_decorating_result(**_: Any):
            return lambda fn: fn

        @staticmethod
        def after_message_sent(**_: Any):
            return lambda fn: fn

        @staticmethod
        def on_llm_request(**_: Any):
            return lambda fn: fn

    class _MessageChain:
        def __init__(self, chain=None) -> None:
            self.chain = chain or []

        def use_markdown(self, _: bool):
            return self

    class _AstrMessageEvent:
        pass

    class _Star:
        def __init__(self, context: Any) -> None:
            self.context = context

    class _StarTools:
        @staticmethod
        def get_data_dir(_: str) -> str:
            return temp_data_dir

    class _Context:
        pass

    class _FakeImage:
        @staticmethod
        def fromBytes(b: bytes):
            return ("image", b)

    class _FakePlain:
        def __init__(self, text: str) -> None:
            self.text = text

    event_mod.AstrMessageEvent = _AstrMessageEvent
    event_mod.MessageChain = _MessageChain
    event_mod.filter = _Filter
    star_mod.Context = _Context
    star_mod.Star = _Star
    star_mod.StarTools = _StarTools
    star_mod.register = lambda *a, **k: (lambda cls: cls)
    msg_mod.Image = _FakeImage
    msg_mod.Plain = _FakePlain
    core_star_star.star_map = {}
    core_agent_tool.ToolSet = _FakeToolSet
    core_provider_ent.ProviderRequest = _FakeProviderRequest

    for name, mod in {
        "astrbot": astrbot,
        "astrbot.api": api,
        "astrbot.api.event": event_mod,
        "astrbot.api.star": star_mod,
        "astrbot.api.message_components": msg_mod,
        "astrbot.core": core_mod,
        "astrbot.core.star": core_star_mod,
        "astrbot.core.star.star": core_star_star,
        "astrbot.core.agent": core_agent,
        "astrbot.core.agent.tool": core_agent_tool,
        "astrbot.core.provider": core_provider,
        "astrbot.core.provider.entities": core_provider_ent,
    }.items():
        sys.modules[name] = mod


_TMP_DIR = tempfile.mkdtemp(prefix="orianna_plugin_test_")
_install_astrbot_stubs(_TMP_DIR)

lol_zh_cn = importlib.import_module("orianna.lol_zh_cn")
orianna_main = importlib.import_module("orianna.main")


class _FakeToolManager:
    def __init__(self, tool_names: tuple[str, ...]) -> None:
        self._funcs = {n: _FakeTool(n, active=True) for n in tool_names}

    def get_func(self, name: str) -> _FakeTool | None:
        return self._funcs.get(name)


class _FakeContext:
    def __init__(self, tool_names: tuple[str, ...], admins: list[str] | None = None) -> None:
        self._mgr = _FakeToolManager(tool_names)
        self._admins = admins or []

    def get_llm_tool_manager(self) -> _FakeToolManager:
        return self._mgr

    def get_config(self, **_: Any) -> dict[str, Any]:
        return {"admins_id": self._admins}


class _FakeEvent:
    def __init__(
        self,
        *,
        group_id: str = "5CF6FE79B71C56A7E052AF6D52B4757C",
        sender_id: str = "298DD4F2233E0A05CDA0817550357BD1",
        is_admin: bool = False,
        msg_id: str = "msg-1",
    ) -> None:
        self._gid = group_id
        self._sid = sender_id
        self._admin = is_admin
        self.unified_msg_origin = f"xiaole-qq-official:GroupMessage:{group_id}"
        self.message_obj = types.SimpleNamespace(message_id=msg_id)

    def get_group_id(self) -> str:
        return self._gid

    def get_sender_id(self) -> str:
        return self._sid

    def is_admin(self) -> bool:
        return self._admin


class TestOriannaPlugin(unittest.TestCase):
    def _make_plugin(self, *, admins: list[str] | None = None) -> Any:
        ctx = _FakeContext(orianna_main._ORIANNA_ALL_TOOL_NAMES, admins=admins)
        cfg = {
            "hub_url": "http://orianna-hub:3850",
            "bot_token": "test-bot-token",
            "official_group_openid": "5CF6FE79B71C56A7E052AF6D52B4757C",
        }
        plugin = orianna_main.OriannaPlugin(ctx, cfg)
        plugin._bg_started = True  # avoid spawning real polling loops in unit tests
        return plugin

    def test_item_tags_and_search(self) -> None:
        self.assertIn("anti_heal", lol_zh_cn.item_tags(3033))
        self.assertIn("anti_heal_completed", lol_zh_cn.item_tags(223033))
        self.assertIn("anti_heal_component", lol_zh_cn.item_tags(3123))
        self.assertIn("anti_shield", lol_zh_cn.item_tags(6695))
        self.assertIn("anti_shield", lol_zh_cn.item_tags(226695))
        self.assertEqual(lol_zh_cn.item_tags(3031), [])

        hits = lol_zh_cn.search_items_zh("重伤 破盾")
        hit_ids = {h["id"] for h in hits}
        for expected in (3033, 3165, 3075, 6609, 3123, 3916, 3076, 6695, 223033, 226695):
            self.assertIn(expected, hit_ids)

        enriched = lol_zh_cn.enrich_dataset_row({"item0": 3033, "item1": 6695, "item6": 2052})
        self.assertEqual(enriched["item0_zh"], "凡性的提醒")
        self.assertEqual(enriched["item1_zh"], "巨蛇之牙")
        self.assertEqual(enriched["has_anti_heal"], 1)
        self.assertEqual(enriched["has_anti_shield"], 1)

    def test_expose_lol_tools_fixes_persona_allowlist_drift_and_admin_scoping(self) -> None:
        plugin = self._make_plugin(admins=["ADMIN_OPENID"])

        # Simulate production persona that only had the legacy 10 tools (missing schema/query/timeline/context)
        legacy_tools = [
            _FakeTool("lol_recent_matches"),
            _FakeTool("lol_match_review"),
            _FakeTool("lol_craft_plugin"),
            _FakeTool("lol_admin_bind_account"),
        ]

        # 1. Authorized group + regular member -> all 16 user tools exposed, admin tools stripped!
        ev_user = _FakeEvent(sender_id="REGULAR_USER", is_admin=False)
        req_user = _FakeProviderRequest(func_tool=_FakeToolSet(list(legacy_tools)))
        asyncio.run(plugin.expose_lol_tools(ev_user, req_user))
        for expected in (
            "lol_metrics_schema",
            "lol_query_dataset",
            "lol_match_context_dataset",
            "lol_timeline_overview",
            "lol_timeline_laning",
            "lol_timeline_objectives",
            "lol_timeline_turning_points",
            "lol_timeline_player_pacing",
        ):
            self.assertIn(expected, req_user.func_tool.names)
        self.assertNotIn("lol_admin_bind_account", req_user.func_tool.names)
        self.assertNotIn("lol_admin_unbind_account", req_user.func_tool.names)
        self.assertIn("lol_match_context_dataset", req_user.system_prompt)

        # 2. Authorized group + superuser -> admin tools also exposed
        ev_admin = _FakeEvent(sender_id="ADMIN_OPENID", is_admin=True)
        req_admin = _FakeProviderRequest(func_tool=_FakeToolSet(list(legacy_tools)))
        asyncio.run(plugin.expose_lol_tools(ev_admin, req_admin))
        self.assertIn("lol_admin_bind_account", req_admin.func_tool.names)
        self.assertIn("lol_admin_unbind_account", req_admin.func_tool.names)

        # 3. Disallowed group -> all lol_* tools removed and system_prompt untouched
        ev_other = _FakeEvent(group_id="UNALLOWED_GROUP_ID")
        req_other = _FakeProviderRequest(func_tool=_FakeToolSet(list(legacy_tools)))
        asyncio.run(plugin.expose_lol_tools(ev_other, req_other))
        self.assertEqual(req_other.func_tool.names, set())
        self.assertEqual(req_other.system_prompt, "")

    def test_craft_plugin_dry_run_and_match_review_silent_never_queue_cards(self) -> None:
        plugin = self._make_plugin()
        ev = _FakeEvent()

        captured_bodies: list[dict[str, Any]] = []

        async def _fake_hub(method: str, path: str, *, params=None, json_body=None):
            if path.endswith("/craft-plugin"):
                captured_bodies.append(json_body or {})
                return {
                    "valid": True,
                    "errors": [],
                    "resolvedPlayers": [{"gameName": "春秋蝉", "puuid": "p1"}],
                    "skippedCount": 0,
                    "previewDatasets": [{"player": {"gameName": "春秋蝉", "puuid": "p1"}, "rows": [{"x": 1}]}],
                    "shareUrl": None,
                }
            if "/match/" in path:
                return {
                    "detail": {"match_info": {"platform_id": "TENCENT_TJ101", "game_id": 1, "queue_id": 2400, "game_duration": 900}, "participants": []},
                    "groupMembers": [],
                    "shareUrl": "https://orianna.mchaut.top/s/abc",
                }
            return {}

        plugin._hub_request = _fake_hub
        plugin._queue_card_for_event = AsyncMock(return_value=True)

        cfg_str = json.dumps(
            {
                "manifest": {"id": "p", "name": "test"},
                "layout": {"grid": "col-span-1", "mount": ["compare"]},
                "dataQuery": {"entity": "match_games", "metrics": [{"field": "has_anti_heal", "aggregate": "avg", "alias": "r"}]},
                "visualization": {"type": "bar", "series": [{"field": "r", "name": "重伤率"}]},
            }
        )

        # dry_run=True -> createShare=False and zero card queued
        out_dry = json.loads(asyncio.run(plugin.lol_craft_plugin(ev, cfg_str, targets="all", dry_run=True)))
        self.assertTrue(out_dry["valid"])
        self.assertTrue(out_dry["dryRun"])
        self.assertFalse(out_dry["cardAttached"])
        self.assertFalse(captured_bodies[-1]["createShare"])
        plugin._queue_card_for_event.assert_not_awaited()

        # attach_card=False -> zero card queued
        out_silent = json.loads(asyncio.run(plugin.lol_craft_plugin(ev, cfg_str, targets="all", attach_card=False)))
        self.assertTrue(out_silent["valid"])
        self.assertFalse(out_silent["cardAttached"])
        plugin._queue_card_for_event.assert_not_awaited()

        # lol_match_review(attach_card=False) -> zero card queued
        out_mr = json.loads(
            asyncio.run(
                plugin.lol_match_review(
                    ev, platform_id="TENCENT_TJ101", game_id=1, attach_card=False
                )
            )
        )
        self.assertFalse(out_mr["cardAttached"])
        plugin._queue_card_for_event.assert_not_awaited()

    def test_lol_metrics_schema_includes_item_catalog_matches(self) -> None:
        plugin = self._make_plugin()
        ev = _FakeEvent()

        async def _fake_hub(method: str, path: str, *, params=None, json_body=None):
            return {"derivedColumns": [{"field": "has_anti_heal"}], "statColumns": []}

        plugin._hub_request = _fake_hub
        res = json.loads(asyncio.run(plugin.lol_metrics_schema(ev, keyword="重伤 破盾")))
        ids = {x["id"] for x in res.get("itemCatalogMatches", [])}
        self.assertIn(3033, ids)
        self.assertIn(6695, ids)

    def test_lol_match_context_dataset_100_mayhem_games_ranking_and_shell_staging(self) -> None:
        plugin = self._make_plugin()
        ev = _FakeEvent()

        # Build 100 synthetic Mayhem (queue 2400) matches matching production patterns:
        # - 30 high enemy heal games (enemy totalHeal=90,000, maxHeal=35,000 Soraka)
        # - 20 high enemy shield games (enemy effectiveHealAndShielding=18,000, shieldingOnTeammates=9,000 Lulu)
        # - 50 normal games (enemy totalHeal=28,000, effectiveHealAndShielding=1,500)
        # Alice ("春秋蝉") builds anti-heal in 24/30 high-heal games and Serpent's Fang in 16/20 high-shield games.
        # Bob ("救 赎") builds anti-heal in 3/30 high-heal games and Serpent's Fang in 2/20 high-shield games.
        raw_matches = []
        for idx in range(1, 101):
            hi_heal = idx <= 30
            hi_shield = 21 <= idx <= 40  # overlaps 10 games with hi_heal
            enemy_heal = 90000 if hi_heal else 28000
            enemy_max_heal = 35000 if hi_heal else 9000
            enemy_eff_hs = 18000 if hi_shield else 1500
            enemy_ally_shield = 9000 if hi_shield else 500

            alice_ah = hi_heal and idx <= 24
            alice_as = hi_shield and idx <= 36
            bob_ah = hi_heal and idx <= 3
            bob_as = hi_shield and idx <= 22

            enemy_stats = {
                "teamId": 200,
                "win": False,
                "participantCount": 5,
                "totalHeal": enemy_heal,
                "healPerMinute": round(enemy_heal / 15.0, 1),
                "healsOnTeammates": 25000 if hi_heal else 2000,
                "shieldingOnTeammates": enemy_ally_shield,
                "effectiveHealAndShielding": enemy_eff_hs,
                "effectiveHealAndShieldingPerMinute": round(enemy_eff_hs / 15.0, 1),
                "damageSelfMitigated": 120000,
                "maxHeal": enemy_max_heal,
                "maxHealChampionId": 16,
                "maxHealChampionName": "Soraka",
                "maxEffectiveHealAndShielding": enemy_eff_hs,
                "maxShieldChampionId": 117,
                "maxShieldChampionName": "Lulu",
                "champions": [{"championId": 16, "championName": "Soraka"}, {"championId": 117, "championName": "Lulu"}],
            }

            raw_matches.append(
                {
                    "platformId": "TENCENT_TJ101",
                    "gameId": 401244000000 + idx,
                    "queueId": 2400,
                    "gameMode": "KIWI",
                    "gameCreation": 1797900000000 + idx * 60000,
                    "gameDuration": 900,
                    "participantCount": 10,
                    "hasFullEnemyContext": True,
                    "teamStats": {"200": enemy_stats},
                    "groupMembers": [
                        {
                            "qqOpenid": "QQ_ALICE",
                            "puuid": "p-alice",
                            "gameName": "春秋蝉",
                            "teamId": 100,
                            "championId": 61,
                            "championName": "Orianna",
                            "win": True,
                            "kills": 10,
                            "deaths": 5,
                            "assists": 20,
                            "damage": 35000,
                            "items": ([3165] if alice_ah else [6655]) + ([6695] if alice_as else [3020]),
                            "antiHealItems": [3165] if alice_ah else [],
                            "antiHealCompletedItems": [3165] if alice_ah else [],
                            "antiShieldItems": [6695] if alice_as else [],
                            "hasAntiHeal": alice_ah,
                            "hasAntiHealCompleted": alice_ah,
                            "hasAntiShield": alice_as,
                            "hasAntiHealOrShield": alice_ah or alice_as,
                            "enemyTeamStats": enemy_stats,
                        },
                        {
                            "qqOpenid": "QQ_BOB",
                            "puuid": "p-bob",
                            "gameName": "救 赎",
                            "teamId": 100,
                            "championId": 157,
                            "championName": "Yasuo",
                            "win": True,
                            "kills": 8,
                            "deaths": 8,
                            "assists": 15,
                            "damage": 28000,
                            "items": ([3033] if bob_ah else [3031]) + ([6695] if bob_as else [3006]),
                            "antiHealItems": [3033] if bob_ah else [],
                            "antiHealCompletedItems": [3033] if bob_ah else [],
                            "antiShieldItems": [6695] if bob_as else [],
                            "hasAntiHeal": bob_ah,
                            "hasAntiHealCompleted": bob_ah,
                            "hasAntiShield": bob_as,
                            "hasAntiHealOrShield": bob_ah or bob_as,
                            "enemyTeamStats": enemy_stats,
                        },
                    ],
                }
            )

        staged_payloads: list[dict[str, Any]] = []

        async def _fake_hub(method: str, path: str, *, params=None, json_body=None):
            self.assertEqual(path, "/api/v1/bot/group/5CF6FE79B71C56A7E052AF6D52B4757C/matches-context")
            self.assertEqual(json_body["queueIds"], [2400])
            self.assertEqual(json_body["limit"], 100)
            return {
                "status": "available",
                "scope": "group_recent",
                "resolvedPlayers": [{"gameName": "春秋蝉"}, {"gameName": "救 赎"}],
                "skippedCount": 0,
                "matchCount": 100,
                "fullRosterMatchCount": 100,
                "matches": raw_matches,
            }

        async def _fake_stage(_event, payload):
            staged_payloads.append(payload)
            return "/workspace/orianna_data_test.json", "orianna_data_test.json", None

        plugin._hub_request = _fake_hub
        plugin._stage_dataset_for_group_shell = _fake_stage
        plugin._queue_card_for_event = AsyncMock(return_value=True)

        res = json.loads(
            asyncio.run(
                plugin.lol_match_context_dataset(
                    ev, targets="all", scope="group_recent", queue_id=2400, limit=100, save_for_shell=True
                )
            )
        )
        self.assertEqual(res["status"], "available")
        self.assertEqual(res["matchCount"], 100)
        self.assertEqual(res["fullRosterMatchCount"], 100)
        self.assertTrue(res["shellReady"])
        self.assertEqual(res["shellWorkspacePath"], "/workspace/orianna_data_test.json")
        # Never queues any PNG card
        plugin._queue_card_for_event.assert_not_awaited()

        lb = res["summary"]["antiHealShieldLeaderboard"]
        self.assertEqual(len(lb), 2)
        self.assertEqual(lb[0]["player"], "春秋蝉")
        self.assertEqual(lb[1]["player"], "救 赎")
        self.assertEqual(lb[0]["highEnemyHealGames"], 30)
        self.assertEqual(lb[0]["highEnemyHealAntiHealGames"], 24)
        self.assertEqual(lb[0]["highEnemyHealAntiHealRatePct"], 80.0)
        self.assertEqual(lb[0]["highEnemyShieldGames"], 20)
        self.assertEqual(lb[0]["highEnemyShieldAntiShieldGames"], 16)
        self.assertEqual(lb[0]["highEnemyShieldAntiShieldRatePct"], 80.0)
        self.assertEqual(lb[0]["counterItemBreakdown"]["莫雷洛秘典"], 24)
        self.assertEqual(lb[0]["counterItemBreakdown"]["巨蛇之牙"], 16)
        self.assertEqual(lb[1]["highEnemyHealAntiHealRatePct"], 10.0)

        # Verify staged JSON for group_shell contains full localized memberRows & matches
        self.assertEqual(len(staged_payloads), 1)
        self.assertEqual(len(staged_payloads[0]["memberRows"]), 200)
        self.assertEqual(staged_payloads[0]["memberRows"][0]["queue_zh"], "海克斯大乱斗")
        self.assertEqual(staged_payloads[0]["memberRows"][0]["enemy_top_healer_zh"], "索拉卡")


if __name__ == "__main__":
    unittest.main()
