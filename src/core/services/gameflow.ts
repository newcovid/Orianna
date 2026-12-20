// src/core/services/gameflow.ts
// LCU auto-discovery, reconnect state machine (`Disconnected` <-> `Connected`),
// post-game match/timeline auto-sync, and system tray status/action bridge.

import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { matchIngestor } from '../ingestors';
import { isTauriRuntime } from '../providers';
import { useUserStore } from '../../store/user';
import { cloudSyncService } from './cloud-sync';

export type LcuConnectionState = 'Disconnected' | 'Connected';

const CONNECTED_POLL_MS = 5_000;
const DISCONNECTED_BACKOFF_MS = [5_000, 10_000, 15_000] as const;
const MAX_CONSECUTIVE_FAILURES = 3;
const POST_GAME_SYNC_DELAY_MS = 10_000;
const TRAY_SYNC_EVENT = 'orianna://tray-sync';

const PHASE_LABELS: Record<string, string> = {
    Lobby: '房间中',
    Matchmaking: '匹配中',
    ReadyCheck: '准备确认',
    ChampSelect: '英雄选择',
    InProgress: '对局中',
    WaitingForStats: '结算中',
    PreEndOfGame: '结算中',
    EndOfGame: '已结算',
    Reconnect: '等待重连',
};

export class GameflowService {
    private isRunning = false;
    private state: LcuConnectionState = 'Disconnected';
    private currentPhase = 'None';
    private consecutiveFailures = 0;
    private reconnectAttempts = 0;
    private isProbing = false;
    private loopTimer: ReturnType<typeof setTimeout> | null = null;
    private postGameTimer: ReturnType<typeof setTimeout> | null = null;
    private unlistenTraySync: UnlistenFn | null = null;
    private lastTrayKey = '';

    public get connectionState(): LcuConnectionState {
        return this.state;
    }

    public get phase(): string {
        return this.currentPhase;
    }

    startListening() {
        if (this.isRunning) return;
        if (!isTauriRuntime()) return;

        this.isRunning = true;
        this.consecutiveFailures = 0;
        this.reconnectAttempts = 0;
        this.currentPhase = 'None';
        this.lastTrayKey = '';

        const userStore = useUserStore();
        this.state = matchIngestor.isConnected() && userStore.isLcuConnected
            ? 'Connected'
            : 'Disconnected';

        void this.syncTrayStatus();
        void this.bindTraySyncListener();
        this.scheduleNextTick(this.getCurrentIntervalMs());
    }

    stopListening() {
        this.isRunning = false;

        if (this.loopTimer) {
            clearTimeout(this.loopTimer);
            this.loopTimer = null;
        }
        if (this.postGameTimer) {
            clearTimeout(this.postGameTimer);
            this.postGameTimer = null;
        }
        if (this.unlistenTraySync) {
            this.unlistenTraySync();
            this.unlistenTraySync = null;
        }
    }

    private getCurrentIntervalMs(): number {
        if (this.state === 'Connected') {
            return CONNECTED_POLL_MS;
        }
        const idx = Math.min(this.reconnectAttempts, DISCONNECTED_BACKOFF_MS.length - 1);
        return DISCONNECTED_BACKOFF_MS[idx];
    }

    private scheduleNextTick(delayMs: number) {
        if (!this.isRunning) return;
        if (this.loopTimer) {
            clearTimeout(this.loopTimer);
        }
        this.loopTimer = setTimeout(() => {
            this.loopTimer = null;
            void this.tick();
        }, delayMs);
    }

    private async bindTraySyncListener() {
        if (this.unlistenTraySync || !isTauriRuntime()) return;
        try {
            const unlisten = await listen(TRAY_SYNC_EVENT, () => {
                void this.handleTraySyncRequest();
            });
            // Guard against stopListening() called while listen() was awaiting.
            if (!this.isRunning) {
                unlisten();
                return;
            }
            this.unlistenTraySync = unlisten;
        } catch (err) {
            if (import.meta.env.DEV) {
                console.warn('[Orianna Gameflow] 注册托盘同步事件监听失败:', err);
            }
        }
    }

    private async handleTraySyncRequest() {
        if (!this.isRunning) return;
        const userStore = useUserStore();
        if (userStore.isHubMode) {
            await userStore.refreshHubPlayers();
            return;
        }

        if (this.state === 'Disconnected' || !matchIngestor.isConnected()) {
            if (!this.isProbing) {
                this.isProbing = true;
                try {
                    await this.handleDisconnectedTick();
                } finally {
                    this.isProbing = false;
                }
                if (this.state === 'Connected') {
                    this.scheduleNextTick(CONNECTED_POLL_MS);
                }
            }
        }

        if (userStore.isLcuConnected) {
            await userStore.smartSync(true);
            if (cloudSyncService.isActive()) {
                cloudSyncService.scheduleAutoFlush(500);
            }
        } else if (cloudSyncService.isActive()) {
            cloudSyncService.scheduleAutoFlush(200);
        }
    }

    private async tick() {
        if (!this.isRunning) return;
        if (this.isProbing) {
            this.scheduleNextTick(this.getCurrentIntervalMs());
            return;
        }

        this.isProbing = true;
        try {
            if (this.state === 'Disconnected') {
                await this.handleDisconnectedTick();
            } else {
                await this.handleConnectedTick();
            }
        } finally {
            this.isProbing = false;
            if (this.isRunning) {
                this.scheduleNextTick(this.getCurrentIntervalMs());
            }
        }
    }

    private async handleDisconnectedTick() {
        const userStore = useUserStore();

        if (matchIngestor.isConnected() && userStore.isLcuConnected) {
            this.transitionToConnected();
            return;
        }

        const connected = await userStore.initConnection({ silent: true });
        if (connected && matchIngestor.isConnected() && userStore.isLcuConnected) {
            this.transitionToConnected();
        } else {
            this.reconnectAttempts = Math.min(
                this.reconnectAttempts + 1,
                DISCONNECTED_BACKOFF_MS.length - 1
            );
            void this.syncTrayStatus();
        }
    }

    private async handleConnectedTick() {
        const userStore = useUserStore();
        if (!matchIngestor.isConnected() || !userStore.isLcuConnected) {
            this.transitionToDisconnected();
            return;
        }

        try {
            const phase = await matchIngestor.getGameflowPhase();
            if (typeof phase !== 'string') {
                throw new Error('LCU returned non-string gameflow phase');
            }
            this.consecutiveFailures = 0;

            // Transition from InProgress -> WaitingForStats / EndOfGame / None means a match just ended.
            if (
                this.currentPhase === 'InProgress' &&
                ['WaitingForStats', 'EndOfGame', 'None'].includes(phase)
            ) {
                if (import.meta.env.DEV) {
                    console.log('[Orianna Gameflow] 检测到对局结束，10 秒后自动拉取最新 10 人战绩与时间线...');
                }
                if (this.postGameTimer) clearTimeout(this.postGameTimer);
                this.postGameTimer = setTimeout(async () => {
                    this.postGameTimer = null;
                    try {
                        await useUserStore().syncAfterGame();
                    } catch (err) {
                        console.error('[Orianna Gameflow] 局后自动同步失败:', err);
                    }
                }, POST_GAME_SYNC_DELAY_MS);
            }

            if (phase !== this.currentPhase) {
                this.currentPhase = phase;
                void this.syncTrayStatus();
            }
        } catch {
            this.consecutiveFailures++;
            if (this.consecutiveFailures >= MAX_CONSECUTIVE_FAILURES) {
                if (import.meta.env.DEV) {
                    console.log(
                        `[Orianna Gameflow] 连续 ${MAX_CONSECUTIVE_FAILURES} 次心跳失败，判定客户端已退出，切换至后台重连探测`
                    );
                }
                this.transitionToDisconnected();
            }
        }
    }

    private transitionToConnected() {
        this.state = 'Connected';
        this.consecutiveFailures = 0;
        this.reconnectAttempts = 0;
        this.currentPhase = 'None';
        if (import.meta.env.DEV) {
            console.log('[Orianna Gameflow] 已连接英雄联盟客户端，心跳间隔重置为 5s');
        }
        void this.syncTrayStatus();
    }

    private transitionToDisconnected() {
        this.state = 'Disconnected';
        this.consecutiveFailures = 0;
        this.reconnectAttempts = 0;
        this.currentPhase = 'None';
        if (this.postGameTimer) {
            clearTimeout(this.postGameTimer);
            this.postGameTimer = null;
        }
        matchIngestor.disconnect();
        useUserStore().setDisconnected();
        void this.syncTrayStatus();
    }

    private async syncTrayStatus() {
        if (!isTauriRuntime()) return;

        let tooltip: string;
        let statusText: string;

        if (this.state === 'Connected') {
            const player = useUserStore().localPlayer;
            const displayName = player
                ? player.tagLine
                    ? `${player.gameName}#${player.tagLine}`
                    : player.gameName
                : '召唤师';
            const phaseLabel = PHASE_LABELS[this.currentPhase];
            tooltip = phaseLabel
                ? `Orianna · 已连接 ${displayName} (${phaseLabel})`
                : `Orianna · 已连接 ${displayName}`;
            statusText = phaseLabel
                ? `状态：已连接 ${displayName} · ${phaseLabel}`
                : `状态：已连接 ${displayName}`;
        } else {
            tooltip = 'Orianna · 等待英雄联盟客户端启动';
            statusText = '状态：未检测到客户端（后台自动探测）';
        }

        const key = `${tooltip}|${statusText}`;
        if (key === this.lastTrayKey) return;
        this.lastTrayKey = key;

        try {
            await invoke<void>('update_tray_status', { tooltip, statusText });
        } catch {
            // Best-effort tray status update
        }
    }
}

export const gameflowService = new GameflowService();
