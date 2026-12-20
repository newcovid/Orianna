// src/core/plugins/engine.ts
// Visualization builder powered by the hardened Rust `orianna-core` plugin SQL compiler
// via the unified `DataProvider` abstraction, styled in Refined Editorial Ligne Claire v2.

import { METRICS_MAP } from '../../constants/metrics';
import { getQueueName, getPositionName } from '../../constants/game-dict';
import {
    getLigneClaireTokens,
    getLigneClaireChartPalette,
    harmonizeLigneClaireColor,
    isDarkTheme,
} from '../../assets/ligne-claire';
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
        const isDark = isDarkTheme();
        const tokens = getLigneClaireTokens(isDark);
        const palette = getLigneClaireChartPalette(isDark);
        const isAggregateMode = viz.compareMode === 'aggregate' && allPlayers.length > 1;

        if (viz.type === 'stat-card') {
            return {
                isEcharts: false,
                type: 'stat-card',
                data: datasets.map((ds) => ({
                    player: ds.player,
                    stats: viz.series.map((s, idx) => {
                        const row = ds.rows[0] || {};
                        return {
                            label: s.name,
                            value: round2(row[s.field]),
                            color: s.color || palette[idx % palette.length],
                        };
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

        const configuredColors = viz.series.map((s) => s.color).filter(Boolean);
        const seriesColors =
            configuredColors.length > 0
                ? viz.series.map((s, idx) => harmonizeLigneClaireColor(s.color, isDark, idx))
                : palette;

        const option: any = {
            tooltip: {
                trigger: ['radar', 'pie', 'scatter'].includes(viz.type) ? 'item' : 'axis',
                appendToBody: true,
                backgroundColor: tokens.surface,
                borderColor: tokens.ink,
                borderWidth: 1,
                borderRadius: 4,
                textStyle: { color: tokens.text, fontWeight: 500, fontSize: 12 },
                extraCssText: `box-shadow: ${tokens.shadowFloat};`,
            },
            legend: {
                bottom: 0,
                textStyle: { color: tokens.textSecondary, fontWeight: 500, fontSize: 11 },
                icon: 'roundRect',
                itemWidth: 11,
                itemHeight: 7,
                type: 'scroll',
            },
            color: seriesColors,
        };

        if (['line', 'bar', 'scatter'].includes(viz.type)) {
            option.grid = {
                top: 32,
                right: 24,
                bottom: viz.type === 'scatter' ? 44 : 38,
                left: 14,
                containLabel: true,
            };

            option.xAxis = {
                type: 'category',
                axisLabel: { color: tokens.muted },
                axisTick: { show: true, alignWithLabel: true, lineStyle: { color: tokens.axisLine, width: 1 } },
                axisLine: { lineStyle: { color: tokens.axisLine, width: 1 } },
            };
            option.yAxis = {
                type: 'value',
                splitLine: { lineStyle: { color: tokens.gridLine, type: 'dashed', width: 1 } },
                axisLine: { show: true, lineStyle: { color: tokens.axisLine, width: 1 } },
                axisLabel: { color: tokens.muted },
            };

            if (viz.type !== 'scatter') {
                option.tooltip.axisPointer = {
                    type: 'cross',
                    lineStyle: { color: tokens.ink, width: 1, type: 'dashed' },
                    crossStyle: { color: tokens.ink, width: 1, type: 'dashed' },
                    label: {
                        backgroundColor: tokens.surfaceAlt,
                        borderColor: tokens.ink,
                        borderWidth: 1,
                        color: tokens.text,
                        fontWeight: 600,
                    },
                };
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

                option.legend.show = datasets.length > 1;

                option.xAxis = {
                    ...option.xAxis,
                    type: 'value',
                    name: xLabel,
                    nameLocation: 'middle',
                    nameGap: 24,
                    nameTextStyle: { color: tokens.textSecondary, fontWeight: 600, fontSize: 11 },
                    scale: true,
                    splitLine: { show: true, lineStyle: { color: tokens.gridLine, type: 'dashed' } },
                };
                option.yAxis = {
                    ...option.yAxis,
                    type: 'value',
                    name: yLabel,
                    nameLocation: 'end',
                    nameGap: 14,
                    nameTextStyle: {
                        color: tokens.textSecondary,
                        fontWeight: 600,
                        fontSize: 11,
                        width: 88,
                        overflow: 'break',
                        align: 'left',
                        padding: [0, 0, 0, -24],
                    },
                    scale: true,
                    splitLine: { show: true, lineStyle: { color: tokens.gridLine, type: 'dashed' } },
                };

                option.series = datasets.map((ds) => ({
                    name: ds.player?.gameName || 'Scatter',
                    type: 'scatter',
                    symbolSize: 10,
                    itemStyle: {
                        borderColor: tokens.ink,
                        borderWidth: 1,
                        opacity: 0.88,
                    },
                    data: ds.rows.map((r: any) => [round2(r[xField]), round2(r[yField])]),
                }));

                option.tooltip.formatter = function (params: any) {
                    return `<div style="font-weight:700;margin-bottom:4px">${params.seriesName}</div>
                            <div style="font-family:monospace;font-variant-numeric:tabular-nums">${xLabel}: <span style="font-weight:700;color:${params.color}">${params.value[0]}</span></div>
                            <div style="font-family:monospace;font-variant-numeric:tabular-nums">${yLabel}: <span style="font-weight:700;color:${params.color}">${params.value[1]}</span></div>`;
                };
            } else {
                if (isAggregateMode) {
                    option.xAxis.data = datasets.map((ds) => ds.player?.gameName || '未知');
                    option.series = viz.series.map((s, idx) => ({
                        name: s.name,
                        type: viz.type,
                        barMaxWidth: 26,
                        barGap: '18%',
                        itemStyle:
                            viz.type === 'bar'
                                ? {
                                      borderRadius: [2, 2, 0, 0],
                                      borderColor: tokens.ink,
                                      borderWidth: 1,
                                      color: harmonizeLigneClaireColor(s.color, isDark, idx),
                                  }
                                : {
                                      borderColor: tokens.ink,
                                      borderWidth: 1,
                                  },
                        lineStyle: viz.type === 'line' ? { width: 2 } : undefined,
                        data: datasets.map((ds) => (ds.rows[0] ? round2(ds.rows[0][s.field]) : 0)),
                    }));
                } else {
                    const baseRows = datasets[0]?.rows || [];
                    if (viz.xAxis?.format === 'index') {
                        option.xAxis.data = Array.from(
                            { length: baseRows.length },
                            (_, i) => `#${i + 1}`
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
                                smooth: isLine ? 0.2 : false,
                                symbol: isLine ? 'circle' : undefined,
                                symbolSize: isLine ? 6 : undefined,
                                showSymbol: isLine && baseRows.length <= 24,
                                barMaxWidth: 26,
                                barGap: '18%',
                                lineStyle: isLine ? { width: 2 } : undefined,
                                itemStyle: isBar
                                    ? {
                                          borderRadius: [2, 2, 0, 0],
                                          borderColor: tokens.ink,
                                          borderWidth: 1,
                                      }
                                    : {
                                          borderColor: tokens.ink,
                                          borderWidth: 1,
                                      },
                                areaStyle: isLine ? { opacity: 0.12 } : undefined,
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
                radius: '48%',
                center: ['50%', '47%'],
                splitNumber: 4,
                axisNameGap: 6,
                axisName: {
                    color: tokens.textSecondary,
                    fontSize: 10.5,
                    fontWeight: 600,
                    width: 56,
                    overflow: 'break',
                },
                splitLine: { lineStyle: { color: tokens.gridLine, type: 'dashed', width: 1 } },
                axisLine: { lineStyle: { color: tokens.gridLine, width: 1 } },
                splitArea: {
                    show: true,
                    areaStyle: {
                        color: isDark
                            ? ['rgba(237, 231, 219, 0.015)', 'rgba(237, 231, 219, 0.035)']
                            : ['rgba(53, 48, 42, 0.012)', 'rgba(53, 48, 42, 0.032)'],
                    },
                },
            };

            option.series = [
                {
                    type: 'radar',
                    symbol: 'circle',
                    symbolSize: 5,
                    itemStyle: { borderColor: tokens.ink, borderWidth: 1 },
                    lineStyle: { width: 2 },
                    areaStyle: { opacity: 0.13 },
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
                radius: ['32%', '58%'],
                center: ['50%', '46%'],
                itemStyle: {
                    borderRadius: 2,
                    borderColor: tokens.ink,
                    borderWidth: 1,
                },
                label: { color: tokens.textSecondary, width: 76, overflow: 'break', fontWeight: 500, fontSize: 11 },
                labelLine: { length: 10, length2: 12, lineStyle: { color: tokens.inkSubtle, width: 1 } },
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
