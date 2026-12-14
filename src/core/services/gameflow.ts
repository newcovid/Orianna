// src/core/services/gameflow.ts
import { matchIngestor } from '../ingestors';
import { useUserStore } from '../../store/user';

export class GameflowService {
    private isRunning = false;
    private currentPhase = 'None';
    private pendingTimer: ReturnType<typeof setTimeout> | null = null;

    startListening() {
        if (this.isRunning) return;
        this.isRunning = true;
        this.pollGameflow();
    }

    stopListening() {
        this.isRunning = false;
        if (this.pendingTimer) {
            clearTimeout(this.pendingTimer);
            this.pendingTimer = null;
        }
    }

    private async pollGameflow() {
        while (this.isRunning) {
            try {
                if (matchIngestor.isConnected()) {
                    const phase = await matchIngestor.getGameflowPhase();

                    // Transition from InProgress -> EndOfGame / WaitingForStats / None means a match just ended.
                    if (
                        this.currentPhase === 'InProgress' &&
                        ['WaitingForStats', 'EndOfGame', 'None'].includes(phase)
                    ) {
                        console.log('[Orianna Gameflow] 检测到对局结束，10 秒后自动拉取最新 10 人战绩与时间线...');
                        if (this.pendingTimer) clearTimeout(this.pendingTimer);
                        this.pendingTimer = setTimeout(async () => {
                            try {
                                const userStore = useUserStore();
                                await userStore.syncAfterGame();
                            } catch (err) {
                                console.error('[Orianna Gameflow] 局后自动同步失败:', err);
                            }
                        }, 10_000);
                    }
                    this.currentPhase = phase;
                }
            } catch {
                // Silent retry when League Client is temporarily unreachable
            }
            await new Promise((res) => setTimeout(res, 5000));
        }
    }
}

export const gameflowService = new GameflowService();
