# Orianna Hub 自托管与生产部署指南

Orianna Hub 是基于 Rust (Axum + SQLite WAL) 的超轻量级云端战绩中心与 Web Portal，常驻内存约 `20~35 MiB`，与桌面端共享 `orianna-core` 存储引擎和插件 SQL 编译器。

## 1. 社区快速自托管（Docker Compose）

```bash
# 在项目根目录执行
ORIANNA_PUBLIC_BASE_URL=https://lol.example.com \
ORIANNA_COOKIE_SECURE=true \
docker compose -f deploy/compose.selfhost.yaml up -d --build
```

创建首位管理员或邀请码：

```bash
# 方式 A：签发邀请码供浏览器 /login 注册
docker exec orianna-hub /usr/local/bin/orianna-hub admin create-invite --max-uses 5 --note "车队成员"

# 方式 B：直接创建管理员账号
docker exec orianna-hub /usr/local/bin/orianna-hub admin create-user --username admin --password "请更换强密码" --role admin

# 可选：为 AstrBot 机器人签发最小权限 Bot Token
docker exec orianna-hub /usr/local/bin/orianna-hub admin create-bot-token --name "xiaole-bot" --groups "群OpenID1,群OpenID2"
```

## 2. `mchaut.top` 生产上线步骤

1. **DNS 准备**：为 `orianna.mchaut.top` 添加指向 `123.99.202.134` 的 A 记录。
2. **数据目录与权限**（非 root `10001:10001`）：
   ```bash
   sudo mkdir -p /srv/data/orianna /srv/stack/orianna
   sudo chown -R 10001:10001 /srv/data/orianna
   ```
3. **构建与启动**：
   ```bash
   cp deploy/compose.yaml deploy/build.sh /srv/stack/orianna/
   chmod +x /srv/stack/orianna/build.sh
   /srv/stack/orianna/build.sh /tmp/orianna-build local/orianna-hub:2.0.0-alpha.1
   cd /srv/stack/orianna && docker compose up -d
   ```
4. **接入 Caddy**：将 `deploy/Caddyfile.snippet` 追加至 `/srv/stack/caddy/Caddyfile` 并校验重载：
   ```bash
   docker exec caddy caddy validate --config /etc/caddy/Caddyfile
   docker exec caddy caddy reload --config /etc/caddy/Caddyfile
   ```
5. **安装小乐 AstrBot 插件**：
   - 将 `astrbot-plugin/orianna/` 复制至 `/srv/data/astrbot/plugins/orianna/`
   - 在 AstrBot 配置中填入 `hub_url: http://orianna-hub:3850`、`bot_token`（由上面 CLI 生成）与允许的 `official_group_openid`
   - 重载或重启 AstrBot 容器，并在群内发送 `/lol help` 验证。
