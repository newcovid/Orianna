"""FlClash-inspired self-contained HTML -> 2x PNG Bento card renderer for Orianna AstrBot plugin."""
from __future__ import annotations

import asyncio
import html
import logging
import os
from datetime import datetime, timezone
from typing import Any
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError

logger = logging.getLogger(__name__)

_SHANGHAI_TZ = "Asia/Shanghai"

_QUEUE_LABELS: dict[int, str] = {
    420: "单双排",
    440: "灵活组排",
    450: "极地大乱斗",
    400: "匹配模式",
    430: "匹配盲选",
    490: "快速模式",
    1700: "斗魂竞技场",
    1900: "无限火力",
    2400: "海克斯乱斗",
}


def _esc(val: Any) -> str:
    return (
        html.escape(str(val if val is not None else ""), quote=True)
        .replace("{", "&#123;")
        .replace("}", "&#125;")
    )


def _queue_name(queue_id: Any) -> str:
    try:
        qid = int(queue_id)
    except (TypeError, ValueError):
        return "其他模式"
    return _QUEUE_LABELS.get(qid, f"模式 {qid}")


def _fmt_short(val: Any) -> str:
    try:
        num = float(val)
    except (TypeError, ValueError):
        return "0"
    if num >= 10000:
        return f"{num / 1000:.1f}k"
    return str(int(round(num)))


def _fmt_duration(seconds: Any) -> str:
    try:
        sec = max(0, int(seconds))
    except (TypeError, ValueError):
        return "0m"
    m, s = divmod(sec, 60)
    return f"{m}m{s:02d}s"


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


def _base_css(theme: str = "dark") -> str:
    is_light = theme == "light"
    bg = "#f3f5f9" if is_light else "#0e1117"
    surface = "#ffffff" if is_light else "#161b24"
    surface_alt = "#f8fafc" if is_light else "#1d2432"
    border = "rgba(15, 23, 42, 0.08)" if is_light else "rgba(255, 255, 255, 0.08)"
    text = "#0f172a" if is_light else "#f1f5f9"
    muted = "#64748b" if is_light else "#94a3b8"
    accent = "#4f46e5" if is_light else "#818cf8"
    win_bg = "rgba(16, 185, 129, 0.12)"
    win_fg = "#059669" if is_light else "#34d399"
    loss_bg = "rgba(244, 63, 94, 0.12)"
    loss_fg = "#e11d48" if is_light else "#fb7185"
    blue_fg = "#0284c7" if is_light else "#38bdf8"
    red_fg = "#e11d48" if is_light else "#fb7185"

    return f"""
    * {{ box-sizing: border-box; margin: 0; padding: 0; }}
    body {{
      background: {bg};
      color: {text};
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Noto Sans CJK SC", "Microsoft YaHei", sans-serif;
      padding: 16px;
      width: 760px;
    }}
    .card-root {{
      display: flex;
      flex-direction: column;
      gap: 12px;
    }}
    .hero {{
      background: {surface};
      border: 1px solid {border};
      border-radius: 18px;
      padding: 16px 20px;
      display: flex;
      justify-content: space-between;
      align-items: center;
      gap: 12px;
    }}
    .hero-title {{ font-size: 19px; font-weight: 800; letter-spacing: -0.02em; }}
    .hero-sub {{ font-size: 12px; color: {muted}; margin-top: 3px; }}
    .badge {{
      display: inline-flex;
      align-items: center;
      gap: 6px;
      padding: 4px 10px;
      border-radius: 999px;
      font-size: 11px;
      font-weight: 700;
      background: rgba(99, 102, 241, 0.14);
      color: {accent};
      white-space: nowrap;
    }}
    .kpi-grid {{
      display: grid;
      grid-template-columns: repeat(4, 1fr);
      gap: 10px;
    }}
    .kpi {{
      background: {surface};
      border: 1px solid {border};
      border-radius: 14px;
      padding: 12px 14px;
    }}
    .kpi-label {{ font-size: 11px; color: {muted}; font-weight: 600; }}
    .kpi-val {{ font-size: 21px; font-weight: 900; margin-top: 4px; font-variant-numeric: tabular-nums; }}
    .panel {{
      background: {surface};
      border: 1px solid {border};
      border-radius: 16px;
      overflow: hidden;
    }}
    .panel-head {{
      padding: 10px 16px;
      font-size: 12px;
      font-weight: 800;
      display: flex;
      justify-content: space-between;
      align-items: center;
      background: {surface_alt};
      border-bottom: 1px solid {border};
    }}
    .row {{
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 10px;
      padding: 9px 16px;
      border-bottom: 1px solid {border};
      font-size: 12px;
    }}
    .row:last-child {{ border-bottom: none; }}
    .pill-win {{ background: {win_bg}; color: {win_fg}; padding: 2px 8px; border-radius: 6px; font-weight: 800; font-size: 11px; }}
    .pill-loss {{ background: {loss_bg}; color: {loss_fg}; padding: 2px 8px; border-radius: 6px; font-weight: 800; font-size: 11px; }}
    .mono {{ font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-variant-numeric: tabular-nums; }}
    .muted {{ color: {muted}; }}
    .blue {{ color: {blue_fg}; }}
    .red {{ color: {red_fg}; }}
    .win-txt {{ color: {win_fg}; }}
    .loss-txt {{ color: {loss_fg}; }}
    .bar-track {{ width: 92px; height: 6px; border-radius: 999px; background: {border}; overflow: hidden; margin-top: 3px; }}
    .bar-fill {{ height: 100%; border-radius: 999px; }}
    .footer {{
      display: flex;
      justify-content: space-between;
      font-size: 10px;
      color: {muted};
      padding: 0 4px;
    }}
    """


def render_recent_matches_html(payload: dict[str, Any], theme: str = "dark") -> str:
    player = payload.get("player") or {}
    summary = payload.get("summary") or {}
    matches = payload.get("matches") or []

    name = player.get("gameName") or "召唤师"
    tag = player.get("tagLine") or ""
    title_name = f"{name}#{tag}" if tag else name
    win_rate_pct = round(float(summary.get("winRate", 0)) * 100, 1)
    wins = int(summary.get("wins", 0))
    losses = int(summary.get("losses", 0))
    avg_kda = float(summary.get("avgKda", 0))
    avg_dmg = _fmt_short(summary.get("avgDamage", 0))

    rows_html = []
    for m in matches[:10]:
        win = bool(m.get("win"))
        pill = '<span class="pill-win">胜</span>' if win else '<span class="pill-loss">负</span>'
        champ = _esc(m.get("champion_name") or f"英雄#{m.get('champion_id', 0)}")
        qname = _esc(_queue_name(m.get("queue_id")))
        k = int(m.get("kills", 0))
        d = int(m.get("deaths", 0))
        a = int(m.get("assists", 0))
        kda = float(m.get("calc_kda", 0))
        dmg = _fmt_short(m.get("total_damage_dealt_to_champions", 0))
        dur = _fmt_duration(m.get("game_duration", 0))
        tstr = _fmt_time(m.get("game_creation", 0))
        rows_html.append(
            '<div class="row">'
            f'<div style="display:flex;align-items:center;gap:10px;min-width:210px;">'
            f'{pill}'
            f'<div><div style="font-weight:800;">{champ}</div>'
            f'<div class="muted" style="font-size:10px;">{qname} · {dur} · {tstr}</div></div>'
            '</div>'
            f'<div class="mono" style="font-weight:700;">{k} / <span class="loss-txt">{d}</span> / {a} '
            f'<span class="muted">({kda:.2f})</span></div>'
            f'<div class="mono muted">伤害 <strong style="color:inherit;">{dmg}</strong></div>'
            '</div>'
        )

    return (
        '<!doctype html><html lang="zh-CN"><head><meta charset="utf-8">'
        f'<style>{_base_css(theme)}</style></head><body>'
        '<main id="ori-card-root" class="card-root">'
        '<header class="hero">'
        f'<div><div class="hero-title">{_esc(title_name)} · 近期战绩</div>'
        f'<div class="hero-sub">Orianna Hub 授权战绩快照 · 库内共 {int(summary.get("totalInDb", len(matches)))} 场</div></div>'
        f'<span class="badge">样本 {int(summary.get("sampleSize", len(matches)))} 场</span>'
        '</header>'
        '<section class="kpi-grid">'
        f'<div class="kpi"><div class="kpi-label">近期胜率</div><div class="kpi-val {"win-txt" if win_rate_pct >= 50 else "loss-txt"}">{win_rate_pct:.1f}%</div></div>'
        f'<div class="kpi"><div class="kpi-label">胜 / 负</div><div class="kpi-val mono">{wins}W - {losses}L</div></div>'
        f'<div class="kpi"><div class="kpi-label">场均 KDA</div><div class="kpi-val mono">{avg_kda:.2f}</div></div>'
        f'<div class="kpi"><div class="kpi-label">场均英雄伤害</div><div class="kpi-val mono">{avg_dmg}</div></div>'
        '</section>'
        '<section class="panel">'
        '<div class="panel-head"><span>最近对局明细</span><span class="muted">K / D / A · 英雄伤害</span></div>'
        f'{"".join(rows_html) if rows_html else "<div class=row><span class=muted>暂无对局记录</span></div>"}'
        '</section>'
        '<footer class="footer"><span>Orianna v2.0 · 群内授权脱敏视图</span><span>完整交互页见附带链接</span></footer>'
        '</main></body></html>'
    )


def render_match_review_html(payload: dict[str, Any], theme: str = "dark") -> str:
    detail = payload.get("detail") or {}
    info = detail.get("match_info") or {}
    participants = detail.get("participants") or []
    group_members = payload.get("groupMembers") or []
    member_puuids = {m.get("puuid") for m in group_members if m.get("puuid")}

    max_dmg = max(
        [1.0] + [float(p.get("total_damage_dealt_to_champions", 0)) for p in participants]
    )

    team_sections = []
    for team_id, label, cls, bar_color in (
        (100, "蓝色方", "blue", "#38bdf8"),
        (200, "红色方", "red", "#fb7185"),
    ):
        team_players = [p for p in participants if int(p.get("team_id", 0)) == team_id]
        team_kills = sum(int(p.get("kills", 0)) for p in team_players)
        team_win = any(bool(p.get("win")) for p in team_players)
        rows = []
        for p in team_players:
            is_member = p.get("puuid") in member_puuids
            pname = _esc(p.get("riot_id_game_name") or p.get("summoner_name") or p.get("champion_name") or "召唤师")
            champ = _esc(p.get("champion_name") or f"#{p.get('champion_id', 0)}")
            k = int(p.get("kills", 0))
            d = int(p.get("deaths", 0))
            a = int(p.get("assists", 0))
            dmg = float(p.get("total_damage_dealt_to_champions", 0))
            gold = _fmt_short(p.get("gold_earned", 0))
            vision = int(round(float(p.get("vision_score", 0))))
            pct = min(100, int(round((dmg / max_dmg) * 100)))
            hl = ' style="background:rgba(99,102,241,0.10);"' if is_member else ""
            tag_html = '<span class="badge" style="padding:1px 6px;font-size:9px;margin-left:6px;">群友</span>' if is_member else ""
            rows.append(
                f'<div class="row"{hl}>'
                f'<div style="min-width:210px;"><div style="font-weight:800;">{pname}{tag_html}</div>'
                f'<div class="muted" style="font-size:10px;">{champ}</div></div>'
                f'<div class="mono" style="width:96px;text-align:center;font-weight:700;">{k} / <span class="loss-txt">{d}</span> / {a}</div>'
                f'<div style="width:110px;"><div class="mono" style="font-size:10px;">{_fmt_short(dmg)} 伤害</div>'
                f'<div class="bar-track"><div class="bar-fill" style="width:{pct}%;background:{bar_color};"></div></div></div>'
                f'<div class="mono muted" style="width:95px;text-align:right;">{gold}G · 视野 {vision}</div>'
                '</div>'
            )

        team_sections.append(
            '<section class="panel">'
            f'<div class="panel-head"><span class="{cls}">{label} · {"胜利" if team_win else "落败"}</span>'
            f'<span class="mono muted">总击杀 {team_kills}</span></div>'
            f'{"".join(rows)}'
            '</section>'
        )

    tl = detail.get("timeline") or {}
    tl_note = ""
    frames = tl.get("frames") or []
    if len(frames) >= 2:
        diffs = [int(f.get("gold_diff_blue", 0)) for f in frames]
        max_lead = max(diffs)
        min_lead = min(diffs)
        tl_note = f" · 时间线最大蓝方领先 {_fmt_short(max(0, max_lead))} / 红方领先 {_fmt_short(max(0, -min_lead))}"

    return (
        '<!doctype html><html lang="zh-CN"><head><meta charset="utf-8">'
        f'<style>{_base_css(theme)}</style></head><body>'
        '<main id="ori-card-root" class="card-root">'
        '<header class="hero">'
        f'<div><div class="hero-title">{_esc(_queue_name(info.get("queue_id")))} · 10 人复盘面板</div>'
        f'<div class="hero-sub">对局 #{_esc(info.get("game_id"))} · 时长 {_fmt_duration(info.get("game_duration", 0))} · {_fmt_time(info.get("game_creation", 0))}{_esc(tl_note)}</div></div>'
        f'<span class="badge">含 {len(group_members)} 名群友</span>'
        '</header>'
        f'{"".join(team_sections)}'
        '<footer class="footer"><span>非本群授权玩家已自动脱敏</span><span>Orianna Hub 10-Player Engine</span></footer>'
        '</main></body></html>'
    )


def render_synergy_html(payload: dict[str, Any], theme: str = "dark") -> str:
    player = payload.get("player") or {}
    teammates = payload.get("teammates") or []
    name = _esc(player.get("gameName") or "召唤师")

    rows = []
    for idx, t in enumerate(teammates[:8], start=1):
        wr = round(float(t.get("winRate", 0)) * 100, 1)
        games = int(t.get("gamesTogether", 0))
        wins = int(t.get("winsTogether", 0))
        kda_self = float(t.get("avgKdaSelf", 0))
        kda_tm = float(t.get("avgKdaTeammate", 0))
        cls = "win-txt" if wr >= 55 else ("loss-txt" if wr < 45 else "")
        rows.append(
            '<div class="row">'
            f'<div style="font-weight:800;min-width:190px;">#{idx} {_esc(t.get("gameName") or "群友")}</div>'
            f'<div class="mono">同队 <strong>{games}</strong> 场 ({wins}胜)</div>'
            f'<div class="mono {cls}" style="font-weight:900;">胜率 {wr:.1f}%</div>'
            f'<div class="mono muted">KDA {kda_self:.2f} / 队友 {kda_tm:.2f}</div>'
            '</div>'
        )

    return (
        '<!doctype html><html lang="zh-CN"><head><meta charset="utf-8">'
        f'<style>{_base_css(theme)}</style></head><body>'
        '<main id="ori-card-root" class="card-root">'
        '<header class="hero">'
        f'<div><div class="hero-title">{name} · 车队开黑羁绊榜</div>'
        '<div class="hero-sub">仅统计本群已授权成员之间的同队历史战绩</div></div>'
        f'<span class="badge">共 {len(teammates)} 位群友</span>'
        '</header>'
        '<section class="panel">'
        '<div class="panel-head"><span>开黑胜率与 KDA 默契排行</span><span class="muted">按同队场次排序</span></div>'
        f'{"".join(rows) if rows else "<div class=row><span class=muted>暂未找到满足条件的群内同队记录</span></div>"}'
        '</section>'
        '<footer class="footer"><span>Orianna Squad Synergy</span><span>数据来源于 10 人完整对局库</span></footer>'
        '</main></body></html>'
    )


def render_weekly_digest_html(payload: dict[str, Any], theme: str = "dark") -> str:
    days = int(payload.get("days", 7))
    players = payload.get("players") or []

    rows = []
    for idx, p in enumerate(players[:10], start=1):
        wr = round(float(p.get("winRate", 0)) * 100, 1)
        games = int(p.get("games", 0))
        kda = float(p.get("avgKda", 0))
        dmg = _fmt_short(p.get("avgDamage", 0))
        deaths = int(p.get("totalDeaths", 0))
        rows.append(
            '<div class="row">'
            f'<div style="font-weight:800;min-width:165px;">#{idx} {_esc(p.get("gameName") or "群友")}</div>'
            f'<div class="mono">{games} 场</div>'
            f'<div class="mono {"win-txt" if wr >= 50 else "loss-txt"}" style="font-weight:800;">{wr:.1f}%</div>'
            f'<div class="mono">KDA {kda:.2f}</div>'
            f'<div class="mono muted">均伤 {dmg} · 总阵亡 {deaths}</div>'
            '</div>'
        )

    mvp = max(players, key=lambda x: (float(x.get("winRate", 0)), float(x.get("avgKda", 0))), default=None)
    grinder = max(players, key=lambda x: int(x.get("games", 0)), default=None)
    feeder = max(players, key=lambda x: int(x.get("totalDeaths", 0)), default=None)
    carry = max(players, key=lambda x: float(x.get("avgDamage", 0)), default=None)

    return (
        '<!doctype html><html lang="zh-CN"><head><meta charset="utf-8">'
        f'<style>{_base_css(theme)}</style></head><body>'
        '<main id="ori-card-root" class="card-root">'
        '<header class="hero">'
        f'<div><div class="hero-title">本群英雄联盟近 {days} 日周报</div>'
        '<div class="hero-sub">Orianna Hub 车队荣誉与“慈善”榜单</div></div>'
        f'<span class="badge">{len(players)} 位活跃群友</span>'
        '</header>'
        '<section class="kpi-grid">'
        f'<div class="kpi"><div class="kpi-label">本周劳模</div><div class="kpi-val" style="font-size:15px;">{_esc(grinder.get("gameName") if grinder else "-")}</div><div class="muted" style="font-size:11px;">{int(grinder.get("games", 0)) if grinder else 0} 场</div></div>'
        f'<div class="kpi"><div class="kpi-label">大腿担当</div><div class="kpi-val win-txt" style="font-size:15px;">{_esc(mvp.get("gameName") if mvp else "-")}</div><div class="muted" style="font-size:11px;">{round(float(mvp.get("winRate", 0)) * 100, 1) if mvp else 0}% 胜率</div></div>'
        f'<div class="kpi"><div class="kpi-label">输出机器</div><div class="kpi-val" style="font-size:15px;">{_esc(carry.get("gameName") if carry else "-")}</div><div class="muted" style="font-size:11px;">均伤 {_fmt_short(carry.get("avgDamage", 0)) if carry else 0}</div></div>'
        f'<div class="kpi"><div class="kpi-label">阵亡贡献王</div><div class="kpi-val loss-txt" style="font-size:15px;">{_esc(feeder.get("gameName") if feeder else "-")}</div><div class="muted" style="font-size:11px;">阵亡 {int(feeder.get("totalDeaths", 0)) if feeder else 0} 次</div></div>'
        '</section>'
        '<section class="panel">'
        '<div class="panel-head"><span>群友活跃明细</span><span class="muted">场次 · 胜率 · KDA · 均伤</span></div>'
        f'{"".join(rows) if rows else "<div class=row><span class=muted>本周暂无活跃对局数据</span></div>"}'
        '</section>'
        '<footer class="footer"><span>Orianna Weekly Digest</span><span>发送 /lol privacy off 可随时关闭群内共享</span></footer>'
        '</main></body></html>'
    )


class CardRenderer:
    """Async HTML -> 2x PNG renderer using AstrBot html_render with Playwright Chromium fallback."""

    def __init__(self) -> None:
        self._pw = None
        self._browser = None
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
        timeout: float = 6.0,
    ) -> bytes | None:
        try:
            return await asyncio.wait_for(self._render_inner(html_doc, star=star), timeout=timeout)
        except Exception as exc:
            logger.warning("Orianna Bento card rendering unavailable, falling back to text: %s", exc)
            return None

    async def _render_inner(self, html_doc: str, *, star: Any = None) -> bytes | None:
        html_render = getattr(star, "html_render", None) if star is not None else None
        if callable(html_render):
            try:
                rendered = await html_render(html_doc, {}, return_url=False)
                if isinstance(rendered, bytes) and rendered:
                    return rendered
                if isinstance(rendered, str) and os.path.isfile(rendered):
                    with open(rendered, "rb") as f:
                        data = f.read()
                    try:
                        os.unlink(rendered)
                    except OSError:
                        pass
                    if data:
                        return data
            except Exception as exc:
                logger.warning("AstrBot html_render failed, trying Playwright fallback: %s", exc)

        return await self._render_with_playwright(html_doc)

    async def _render_with_playwright(self, html_doc: str) -> bytes | None:
        from playwright.async_api import async_playwright

        async with self._get_lock():
            if self._browser is None or not self._browser.is_connected():
                if self._pw is None:
                    self._pw = await async_playwright().start()
                self._browser = await self._pw.chromium.launch(headless=True)
            context = await self._browser.new_context(
                viewport={"width": 780, "height": 620},
                device_scale_factor=2,
            )
            try:
                page = await context.new_page()
                await page.set_content(html_doc, wait_until="domcontentloaded")
                locator = page.locator("#ori-card-root")
                if await locator.count() > 0:
                    return await locator.screenshot(type="png")
                return await page.screenshot(type="png", full_page=True)
            finally:
                await context.close()

    async def aclose(self) -> None:
        if self._browser is not None:
            try:
                await self._browser.close()
            except Exception:
                pass
            self._browser = None
        if self._pw is not None:
            try:
                await self._pw.stop()
            except Exception:
                pass
            self._pw = None
