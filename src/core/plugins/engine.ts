// src/core/plugins/engine.ts
// Visualization builder powered by the hardened Rust `orianna-core` plugin SQL compiler
// via the unified `DataProvider` abstraction.

import { METRICS_MAP } from '../../constants/metrics';
import { getQueueName, getPositionName } from '../../constants/game-dict';
import { gameDataService } from '../services/game-data';
import { dataProvider, type PlayerDataset } from '../providers';
import type {
    PluginConfig,
    PlayerContext,
    GlobalFilters,
    PluginDataQuery,
    PluginVisualization,
    RenderResult,
} from './types';

export type PluginRenderOutcome =
    | { status: 'ok'; result: RenderResult }
    | { status: 'empty' }
    | { status: 'error'; message: string };

const round2 = (val: any) => (typeof val === 'number' ? Number(val.toFixed(2)) : val);

function formatCategoryValue(field: string, value: any): string {
    if (value === null || value === undefined) return '未知';
    const strVal = String(value);

    if (field === 'position') return getPositionName(strVal);
    if (field === 'queue_id') return getQueueName(Number(value));

    if (field === 'item_id') return gameDataService.getItemName(strVal);
    if (field === 'champion_id') return gameDataService.getChampionName(strVal);
    if (field === 'spell1_id' || field === 'spell2_id') return gameDataService.getSpellName(strVal);
    if (field === 'augment_id') return gameDataService.getAugmentName(strVal);

    return strVal;
}

export class PluginEngine {
    public static async renderPlugin(
        plugin: PluginConfig,
        players: PlayerContext[],
        globalFilters?: GlobalFilters
    ): Promise<PluginRenderOutcome> {
        if (!dataProvider.isReady || !players || players.length === 0) {
            return { status: 'empty' };
        }

        if (!gameDataService.isReady) {
            await gameDataService.init();
        }

        try {
            const datasets: PlayerDataset[] = await dataProvider.runPluginQuery(
                plugin.dataQuery,
                players,
                globalFilters
            );

            const hasData = datasets.some((ds) => ds.rows.length > 0);
            if (!hasData) return { status: 'empty' };

            const result = this.buildVisualization(
                plugin.visualization,
                datasets,
                plugin.dataQuery,
                players
            );
            return { status: 'ok', result };
        } catch (error: any) {
            console.error(`[Orianna Engine] 解析插件 ${plugin.manifest.id} 失败:`, error);
            const message = typeof error === 'string' ? error : error?.message || '未知错误';
            return { status: 'error', message };
        }
    }

    /**
     * Builds a RenderResult directly from pre-fetched datasets (e.g., `/s/:token` public share pages).
     */
    public static buildVisualizationFromDatasets(
        plugin: PluginConfig,
        datasets: PlayerDataset[]
    ): RenderResult {
        const players = datasets.map((d) => d.player);
        return this.buildVisualization(plugin.visualization, datasets, plugin.dataQuery, players);
    }

    private static getFieldLabel(aliasOrField: string, query: PluginDataQuery): string {
        const metric = query.metrics.find((m) => m.alias === aliasOrField || m.field === aliasOrField);
        if (metric && metric.expression) return METRICS_MAP[aliasOrField] || aliasOrField;
        const realField = metric ? metric.field : aliasOrField;
        return METRICS_MAP[realField || ''] || realField || '';
    }

    private static buildVisualization(
        viz: PluginVisualization,
        datasets: PlayerDataset[],
        query: PluginDataQuery,
        allPlayers: PlayerContext[]
    ): RenderResult {
        const isDark = document.documentElement.classList.contains('dark');
        const textColor = isDark ? '#9ca3af' : '#6b7280';
        const splitLineColor = isDark ? 'rgba(255,255,255,0.08)' : 'rgba(0,0,0,0.06)';
        const isAggregateMode = viz.compareMode === 'aggregate' && allPlayers.length > 1;

        if (viz.type === 'stat-card') {
            return {
                isEcharts: false,
                type: 'stat-card',
                data: datasets.map((ds) => ({
                    player: ds.player,
                    stats: viz.series.map((s) => {
                        const row = ds.rows[0] || {};
                        return { label: s.name, value: round2(row[s.field]), color: s.color };
                    }),
                })),
            };
        }

        if (viz.type === 'list') {
            if (isAggregateMode) {
                return {
                    isEcharts: false,
                    type: 'list',
                    data: [
                        {
                            player: null,
                            items: datasets
                                .map((ds) => ({
                                    name: ds.player?.gameName || '未知玩家',
                                    value: ds.rows[0] ? round2(ds.rows[0][viz.series[0].field]) : 0,
                                }))
                                .sort((a, b) => Number(b.value) - Number(a.value)),
                        },
                    ],
                };
            }

            return {
                isEcharts: false,
                type: 'list',
                data: datasets.map((ds) => ({
                    player: ds.player,
                    items: ds.rows.map((r: any) => {
                        const catField =
                            viz.categoryField ||
                            (query.groupBy && query.groupBy.length > 0 ? query.groupBy[0] : '');
                        const rawVal = r[catField];

                        let iconUrl: string | undefined;
                        let tierLevel = 0;

                        if (catField === 'item_id' && rawVal) {
                            iconUrl = gameDataService.getItemIcon(rawVal);
                        } else if (catField === 'champion_id' && rawVal) {
                            iconUrl = gameDataService.getChampionIcon(rawVal);
                        } else if (catField === 'augment_id' && rawVal) {
                            iconUrl = gameDataService.getAugmentIcon(rawVal);
                            tierLevel = gameDataService.getAugmentTier(rawVal);
                        }

                        return {
                            name: formatCategoryValue(catField, rawVal),
                            value: round2(r[viz.series[0].field]),
                            icon: iconUrl,
                            tier: tierLevel,
                        };
                    }),
                })),
            };
        }

        const option: any = {
            tooltip: {
                trigger: ['radar', 'pie', 'scatter'].includes(viz.type) ? 'item' : 'axis',
                appendToBody: true,
                backgroundColor: isDark ? 'rgba(31, 41, 55, 0.9)' : 'rgba(255, 255, 255, 0.9)',
                borderColor: isDark ? '#374151' : '#e5e7eb',
                textStyle: { color: isDark ? '#f3f4f6' : '#111827' },
                backdropFilter: 'blur(4px)',
            },
            legend: {
                bottom: 0,
                textStyle: { color: textColor },
                icon: 'circle',
                type: 'scroll',
            },
            color:
                viz.series.map((s) => s.color).filter(Boolean).length > 0
                    ? viz.series.map((s) => s.color)
                    : ['#10b981', '#38bdf8', '#8b5cf6', '#f59e0b', '#ef4444', '#ec4899', '#14b8a6'],
        };

        if (['line', 'bar', 'scatter'].includes(viz.type)) {
            option.grid = {
                top: 35,
                right: 30,
                bottom: viz.type === 'scatter' ? 45 : 40,
                left: 15,
                containLabel: true,
            };

            option.xAxis = {
                type: 'category',
                axisLabel: { color: textColor },
                axisTick: { show: false },
                axisLine: { lineStyle: { color: splitLineColor } },
            };
            option.yAxis = {
                type: 'value',
                splitLine: { lineStyle: { color: splitLineColor } },
                axisLabel: { color: textColor },
            };

            if (viz.type !== 'scatter') {
                option.tooltip.axisPointer = { type: 'cross', label: { backgroundColor: '#6b7280' } };
            }

            const isChronological = viz.xAxis?.format === 'index' || viz.xAxis?.format === 'time';
            if (isChronological && !isAggregateMode) {
                datasets.forEach((ds) => {
                    ds.rows = [...ds.rows].reverse();
                });
            }

            if (viz.type === 'scatter' && viz.yAxis) {
                const xField = viz.xAxis?.field || '';
                const yField = viz.yAxis?.field || '';
                const xLabel = this.getFieldLabel(xField, query);
                const yLabel = this.getFieldLabel(yField, query);

                option.legend.show = false;

                option.xAxis = {
                    ...option.xAxis,
                    type: 'value',
                    name: xLabel,
                    nameLocation: 'middle',
                    nameGap: 25,
                    nameTextStyle: { color: textColor, fontWeight: 'bold' },
                    scale: true,
                    splitLine: { lineStyle: { color: splitLineColor, type: 'dashed' } },
                };
                option.yAxis = {
                    ...option.yAxis,
                    type: 'value',
                    name: yLabel,
                    nameLocation: 'end',
                    nameGap: 15,
                    nameTextStyle: {
                        color: textColor,
                        fontWeight: 'bold',
                        width: 85,
                        overflow: 'break',
                        align: 'left',
                        padding: [0, 0, 0, -25],
                    },
                    scale: true,
                    splitLine: { lineStyle: { color: splitLineColor, type: 'dashed' } },
                };

                option.series = datasets.map((ds) => ({
                    name: ds.player?.gameName || 'Scatter',
                    type: 'scatter',
                    symbolSize: 12,
                    itemStyle: {
                        borderColor: isDark ? '#111111' : '#ffffff',
                        borderWidth: 1.5,
                        opacity: 0.85,
                        shadowBlur: 10,
                        shadowColor: 'rgba(0, 0, 0, 0.1)',
                        shadowOffsetY: 4,
                    },
                    data: ds.rows.map((r: any) => [round2(r[xField]), round2(r[yField])]),
                }));

                option.tooltip.formatter = function (params: any) {
                    return `<div style="font-weight:bold;margin-bottom:4px">${params.seriesName}</div>
                            <div>${xLabel}: <span style="font-weight:bold;color:${params.color}">${params.value[0]}</span></div>
                            <div>${yLabel}: <span style="font-weight:bold;color:${params.color}">${params.value[1]}</span></div>`;
                };
            } else {
                if (isAggregateMode) {
                    option.xAxis.data = datasets.map((ds) => ds.player?.gameName || '未知');
                    option.series = viz.series.map((s) => ({
                        name: s.name,
                        type: viz.type,
                        barMaxWidth: 24,
                        barGap: '20%',
                        itemStyle:
                            viz.type === 'bar'
                                ? { borderRadius: [4, 4, 0, 0], color: s.color }
                                : undefined,
                        data: datasets.map((ds) => (ds.rows[0] ? round2(ds.rows[0][s.field]) : 0)),
                    }));
                } else {
                    const baseRows = datasets[0]?.rows || [];
                    if (viz.xAxis?.format === 'index') {
                        option.xAxis.data = Array.from(
                            { length: baseRows.length },
                            (_, i) => `第${i + 1}场`
                        );
                    } else if (viz.xAxis?.format === 'time') {
                        option.xAxis.data = baseRows.map((r: any) => {
                            const date = new Date(r[viz.xAxis!.field]);
                            return `${String(date.getMonth() + 1).padStart(2, '0')}-${String(
                                date.getDate()
                            ).padStart(2, '0')} ${String(date.getHours()).padStart(2, '0')}:${String(
                                date.getMinutes()
                            ).padStart(2, '0')}`;
                        });
                    } else if (viz.categoryField) {
                        option.xAxis.data = baseRows.map((r: any) =>
                            formatCategoryValue(viz.categoryField || '', r[viz.categoryField || ''])
                        );
                    }

                    option.series = [];
                    datasets.forEach((ds) => {
                        viz.series.forEach((s) => {
                            const isLine = viz.type === 'line';
                            const isBar = viz.type === 'bar';

                            option.series.push({
                                name: datasets.length > 1 ? `${ds.player.gameName} - ${s.name}` : s.name,
                                type: viz.type,
                                smooth: isLine,
                                symbol: isLine ? 'circle' : undefined,
                                symbolSize: isLine ? 6 : undefined,
                                showSymbol: false,
                                barMaxWidth: 24,
                                barGap: '20%',
                                itemStyle: isBar ? { borderRadius: [4, 4, 0, 0] } : undefined,
                                areaStyle: isLine ? { opacity: 0.15 } : undefined,
                                data: ds.rows.map((r: any) => round2(r[s.field])),
                            });
                        });
                    });
                }
            }
        }

        if (viz.type === 'radar') {
            option.radar = {
                indicator: viz.series.map((s) => {
                    const ind: any = { name: s.name };
                    if (s.max) {
                        let actualMax = 0;
                        datasets.forEach((ds) => {
                            const val = ds.rows[0] ? Number(ds.rows[0][s.field]) : 0;
                            if (val > actualMax) actualMax = val;
                        });
                        ind.max = actualMax > s.max ? Math.ceil(actualMax * 1.1) : s.max;
                    }
                    return ind;
                }),
                shape: 'polygon',
                radius: '55%',
                center: ['50%', '48%'],
                splitNumber: 4,
                axisName: {
                    color: isDark ? '#e5e7eb' : '#4b5563',
                    fontSize: 11,
                    fontWeight: 'bold',
                },
                splitLine: { lineStyle: { color: splitLineColor } },
                axisLine: { lineStyle: { color: splitLineColor } },
                splitArea: {
                    show: true,
                    areaStyle: {
                        color: isDark
                            ? ['rgba(255,255,255,0.02)', 'rgba(255,255,255,0.05)']
                            : ['rgba(0,0,0,0.02)', 'rgba(0,0,0,0.05)'],
                    },
                },
            };

            option.series = [
                {
                    type: 'radar',
                    symbol: 'circle',
                    symbolSize: 6,
                    itemStyle: { borderWidth: 2 },
                    lineStyle: { width: 2 },
                    areaStyle: { opacity: 0.15 },
                    data: datasets.map((ds) => ({
                        name: ds.player?.gameName || 'Radar',
                        value: viz.series.map((s) => (ds.rows[0] ? round2(ds.rows[0][s.field]) : 0)),
                    })),
                },
            ];
        }

        if (viz.type === 'pie') {
            const commonPieSeries = {
                type: 'pie',
                radius: ['28%', '45%'],
                center: ['50%', '45%'],
                itemStyle: {
                    borderRadius: 8,
                    borderColor: isDark ? '#111111' : '#ffffff',
                    borderWidth: 2.5,
                    shadowBlur: 10,
                    shadowColor: 'rgba(0, 0, 0, 0.1)',
                },
                label: { color: textColor, width: 70, overflow: 'break' },
                labelLine: { length: 10, length2: 12 },
            };

            if (isAggregateMode) {
                option.series = [
                    {
                        ...commonPieSeries,
                        name: viz.series[0].name,
                        data: datasets.map((ds) => ({
                            name: ds.player?.gameName || '未知玩家',
                            value: ds.rows[0] ? round2(ds.rows[0][viz.series[0].field]) : 0,
                        })),
                    },
                ];
            } else {
                const ds = datasets[0];
                if (ds) {
                    option.series = [
                        {
                            ...commonPieSeries,
                            name: viz.series[0].name,
                            data: ds.rows.map((r: any) => {
                                const catField =
                                    viz.categoryField ||
                                    (query.groupBy && query.groupBy.length > 0 ? query.groupBy[0] : '');
                                return {
                                    name: formatCategoryValue(catField, r[catField]),
                                    value: round2(Number(r[viz.series[0].field])),
                                };
                            }),
                        },
                    ];
                }
            }
        }

        return { isEcharts: true, type: viz.type, option };
    }
}
