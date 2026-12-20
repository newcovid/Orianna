// src/assets/ligne-claire.ts
// Refined Editorial Ligne Claire v2 (Hergé / Moebius / Chants of Sennaar)
// Uniform 1px warm-ink hairlines, sunlit limestone paper & calm Moebius night ink,
// mineral flat chart palette, ECharts theme helper, and delicate geometric ornaments.

export interface LigneClaireTokens {
    canvas: string;
    surface: string;
    surfaceAlt: string;
    recessed: string;
    ink: string;
    inkStrong: string;
    inkSubtle: string;
    shadowPaper: string;
    shadowFloat: string;
    shadowInk: string;
    text: string;
    textSecondary: string;
    muted: string;
    cobalt: string;
    cobaltSoft: string;
    vermilion: string;
    vermilionSoft: string;
    ochre: string;
    ochreSoft: string;
    sage: string;
    sageSoft: string;
    plum: string;
    plumSoft: string;
    teal: string;
    tealSoft: string;
    gridLine: string;
    axisLine: string;
}

export const LIGNE_CLAIRE_PALETTE: Record<'light' | 'dark', LigneClaireTokens> = {
    light: {
        canvas: '#F3EDE0',
        surface: '#FCF9F2',
        surfaceAlt: '#F6F1E5',
        recessed: '#EAE2D2',
        ink: '#35302A',
        inkStrong: '#231F1B',
        inkSubtle: '#DDD4C3',
        shadowPaper: '0 1px 0 rgba(35, 31, 27, 0.08)',
        shadowFloat: '3px 3px 0 rgba(35, 31, 27, 0.14)',
        shadowInk: 'rgba(35, 31, 27, 0.14)',
        text: '#231F1B',
        textSecondary: '#5B544A',
        muted: '#8A8174',
        cobalt: '#2C5FA8',
        cobaltSoft: '#E8EFF8',
        vermilion: '#C84B31',
        vermilionSoft: '#F8E8E3',
        ochre: '#C48324',
        ochreSoft: '#F7EEDB',
        sage: '#2A7E5A',
        sageSoft: '#E4F1EA',
        plum: '#68528C',
        plumSoft: '#EEEAF5',
        teal: '#2C828C',
        tealSoft: '#E3F0F1',
        gridLine: '#DDD4C3',
        axisLine: '#35302A',
    },
    dark: {
        canvas: '#141820',
        surface: '#1B212C',
        surfaceAlt: '#202735',
        recessed: '#10141B',
        ink: '#3A4458',
        inkStrong: '#54627D',
        inkSubtle: '#283041',
        shadowPaper: '0 1px 0 rgba(0, 0, 0, 0.28)',
        shadowFloat: '3px 3px 0 rgba(0, 0, 0, 0.40)',
        shadowInk: 'rgba(0, 0, 0, 0.40)',
        text: '#EDE7DB',
        textSecondary: '#A7A094',
        muted: '#726D65',
        cobalt: '#6296DF',
        cobaltSoft: '#1B293E',
        vermilion: '#E5745D',
        vermilionSoft: '#332022',
        ochre: '#DFAA4F',
        ochreSoft: '#2F281B',
        sage: '#4BB583',
        sageSoft: '#172E26',
        plum: '#9D88C4',
        plumSoft: '#262238',
        teal: '#4FB0BA',
        tealSoft: '#172D32',
        gridLine: '#283041',
        axisLine: '#3A4458',
    },
};

export const LIGNE_CLAIRE_CHART_PALETTE: Record<'light' | 'dark', readonly string[]> = {
    light: ['#2C5FA8', '#C84B31', '#2A7E5A', '#C48324', '#68528C', '#2C828C'],
    dark: ['#6296DF', '#E5745D', '#4BB583', '#DFAA4F', '#9D88C4', '#4FB0BA'],
};

export function isDarkTheme(): boolean {
    return typeof document !== 'undefined' && document.documentElement.classList.contains('dark');
}

export function getLigneClaireTokens(isDark = isDarkTheme()): LigneClaireTokens {
    return isDark ? LIGNE_CLAIRE_PALETTE.dark : LIGNE_CLAIRE_PALETTE.light;
}

export function getLigneClaireChartPalette(isDark = isDarkTheme()): string[] {
    return [...(isDark ? LIGNE_CLAIRE_CHART_PALETTE.dark : LIGNE_CLAIRE_CHART_PALETTE.light)];
}

/**
 * Harmonizes legacy Tailwind/SaaS hex accents inside existing plugin JSON manifests
 * into sunlit mineral Ligne Claire inks while leaving custom bespoke colors untouched.
 */
const LEGACY_COLOR_BUCKETS: Record<
    string,
    keyof Pick<LigneClaireTokens, 'cobalt' | 'vermilion' | 'sage' | 'ochre' | 'plum' | 'teal'>
> = {
    '#3b82f6': 'cobalt',
    '#2563eb': 'cobalt',
    '#6366f1': 'cobalt',
    '#4f46e5': 'cobalt',
    '#0ea5e9': 'cobalt',
    '#38bdf8': 'cobalt',
    '#2558a8': 'cobalt',
    '#ef4444': 'vermilion',
    '#dc2626': 'vermilion',
    '#f43f5e': 'vermilion',
    '#e11d48': 'vermilion',
    '#ec4899': 'vermilion',
    '#d14932': 'vermilion',
    '#10b981': 'sage',
    '#059669': 'sage',
    '#22c55e': 'sage',
    '#16a34a': 'sage',
    '#27855e': 'sage',
    '#f59e0b': 'ochre',
    '#d97706': 'ochre',
    '#eab308': 'ochre',
    '#d99429': 'ochre',
    '#8b5cf6': 'plum',
    '#7c3aed': 'plum',
    '#a855f7': 'plum',
    '#6b5597': 'plum',
    '#14b8a6': 'teal',
    '#06b6d4': 'teal',
    '#2a8c96': 'teal',
};

export function harmonizeLigneClaireColor(
    rawColor?: string,
    isDark = isDarkTheme(),
    fallbackIndex = 0
): string {
    const palette = getLigneClaireChartPalette(isDark);
    if (!rawColor) return palette[fallbackIndex % palette.length];

    const normalized = rawColor.trim().toLowerCase();
    const bucket = LEGACY_COLOR_BUCKETS[normalized];
    if (bucket) {
        return getLigneClaireTokens(isDark)[bucket];
    }
    return rawColor;
}

/**
 * Safe deep clone for ECharts option trees that preserves formatter functions.
 */
export function cloneChartOption<T>(value: T): T {
    if (value === null || typeof value !== 'object') return value;
    if (value instanceof Date) return new Date(value.getTime()) as unknown as T;
    if (Array.isArray(value)) {
        return value.map((item) => cloneChartOption(item)) as unknown as T;
    }
    const out: Record<string, any> = {};
    for (const key of Object.keys(value as Record<string, any>)) {
        out[key] = cloneChartOption((value as Record<string, any>)[key]);
    }
    return out as T;
}

/**
 * Applies serene Refined Editorial Ligne Claire v2 treatment to any ECharts option:
 * - Sunlit mineral flat palette
 * - Delicate 1px hairline ink outlines on bars, pie slices, markers, and tooltips
 * - Gentle translucent floating tooltip shadow (no heavy black brick, no blur)
 */
export function applyLigneClaireChartTheme(rawOption: any, isDark: boolean): any {
    if (!rawOption) return rawOption;

    const opt = cloneChartOption(rawOption);
    const tokens = getLigneClaireTokens(isDark);
    const palette = getLigneClaireChartPalette(isDark);
    const monoFont = '"JetBrains Mono", "Cascadia Mono", Consolas, monospace';
    const sansFont = '"Space Grotesk", "Segoe UI", "PingFang SC", "Microsoft YaHei UI", sans-serif';

    opt.textStyle = {
        fontFamily: sansFont,
        color: tokens.text,
        ...opt.textStyle,
    };

    if (Array.isArray(opt.color) && opt.color.length > 0) {
        opt.color = opt.color.map((c: string, idx: number) =>
            harmonizeLigneClaireColor(c, isDark, idx)
        );
    } else {
        opt.color = palette;
    }

    if (opt.tooltip) {
        const cleanTooltip = { ...opt.tooltip };
        delete cleanTooltip.backdropFilter;
        opt.tooltip = {
            ...cleanTooltip,
            appendToBody: true,
            transitionDuration: 0.12,
            backgroundColor: tokens.surface,
            borderColor: tokens.ink,
            borderWidth: 1,
            borderRadius: 4,
            padding: [8, 12],
            textStyle: {
                color: tokens.text,
                fontFamily: sansFont,
                fontSize: 12,
                fontWeight: 500,
                ...(cleanTooltip.textStyle || {}),
            },
            extraCssText: `box-shadow: ${tokens.shadowFloat}; backdrop-filter: none;`,
        };
        if (opt.tooltip.axisPointer) {
            opt.tooltip.axisPointer = {
                ...opt.tooltip.axisPointer,
                lineStyle: {
                    color: tokens.ink,
                    width: 1,
                    type: 'dashed',
                    ...(opt.tooltip.axisPointer.lineStyle || {}),
                },
                crossStyle: {
                    color: tokens.ink,
                    width: 1,
                    type: 'dashed',
                    ...(opt.tooltip.axisPointer.crossStyle || {}),
                },
                label: {
                    backgroundColor: tokens.surfaceAlt,
                    borderColor: tokens.ink,
                    borderWidth: 1,
                    color: tokens.text,
                    fontFamily: monoFont,
                    fontWeight: 600,
                    borderRadius: 3,
                    ...(opt.tooltip.axisPointer.label || {}),
                },
            };
        }
    }

    if (opt.legend) {
        const legends = Array.isArray(opt.legend) ? opt.legend : [opt.legend];
        legends.forEach((leg: any) => {
            leg.icon = leg.icon === 'circle' || !leg.icon ? 'roundRect' : leg.icon;
            leg.itemWidth = leg.itemWidth ?? 11;
            leg.itemHeight = leg.itemHeight ?? 7;
            leg.itemGap = leg.itemGap ?? 14;
            leg.textStyle = {
                ...(leg.textStyle || {}),
                color: tokens.textSecondary,
                fontFamily: sansFont,
                fontSize: 11,
                fontWeight: 500,
            };
            leg.pageTextStyle = { color: tokens.muted };
            leg.pageIconColor = tokens.ink;
            leg.pageIconInactiveColor = tokens.inkSubtle;
        });
    }

    const seriesArr = opt.series ? (Array.isArray(opt.series) ? opt.series : [opt.series]) : [];
    const isCartesian = Boolean(
        opt.xAxis ||
        opt.yAxis ||
        seriesArr.some((s: any) => ['line', 'bar', 'scatter'].includes(s?.type))
    );

    if (isCartesian) {
        opt.grid = { top: 32, bottom: 26, left: 14, right: 16, containLabel: true, ...opt.grid };

        const applyAxisStyle = (axisObj: any, isYAxis: boolean) => {
            if (!axisObj) return;
            const axes = Array.isArray(axisObj) ? axisObj : [axisObj];
            axes.forEach((a: any) => {
                a.axisLabel = {
                    ...(a.axisLabel || {}),
                    color: tokens.muted,
                    fontFamily: monoFont,
                    fontSize: 11,
                    fontWeight: 500,
                };
                a.axisLine = {
                    show: true,
                    ...(a.axisLine || {}),
                    lineStyle: {
                        ...(a.axisLine?.lineStyle || {}),
                        color: tokens.axisLine,
                        width: 1,
                    },
                };
                a.axisTick = {
                    show: !isYAxis,
                    alignWithLabel: true,
                    length: 3,
                    lineStyle: { color: tokens.axisLine, width: 1 },
                    ...(a.axisTick || {}),
                };
                a.splitLine = {
                    show: isYAxis ? true : Boolean(a.splitLine?.show),
                    ...(a.splitLine || {}),
                    lineStyle: {
                        ...(a.splitLine?.lineStyle || {}),
                        color: tokens.gridLine,
                        width: 1,
                        type: 'dashed',
                    },
                };
                if (a.nameTextStyle) {
                    a.nameTextStyle = {
                        ...a.nameTextStyle,
                        color: tokens.textSecondary,
                        fontFamily: sansFont,
                        fontWeight: 600,
                        fontSize: 11,
                    };
                }
            });
        };

        if (opt.xAxis) applyAxisStyle(opt.xAxis, false);
        if (opt.yAxis) applyAxisStyle(opt.yAxis, true);
    } else if (opt.grid) {
        opt.grid = { ...opt.grid, containLabel: true };
    }

    if (opt.radar) {
        const radars = Array.isArray(opt.radar) ? opt.radar : [opt.radar];
        const styledRadars = radars.map((r: any) => ({
            radius: '50%',
            center: ['50%', '48%'],
            shape: 'polygon',
            axisNameGap: 6,
            ...r,
            axisName: {
                fontSize: 10.5,
                fontWeight: 600,
                width: 56,
                overflow: 'break',
                ...(r.axisName || {}),
                color: tokens.textSecondary,
                fontFamily: sansFont,
            },
            axisLine: {
                ...(r.axisLine || {}),
                lineStyle: {
                    ...(r.axisLine?.lineStyle || {}),
                    color: tokens.gridLine,
                    width: 1,
                },
            },
            splitLine: {
                ...(r.splitLine || {}),
                lineStyle: {
                    ...(r.splitLine?.lineStyle || {}),
                    color: tokens.gridLine,
                    width: 1,
                    type: 'dashed',
                },
            },
            splitArea: {
                show: true,
                areaStyle: {
                    color: isDark
                        ? ['rgba(237, 231, 219, 0.015)', 'rgba(237, 231, 219, 0.035)']
                        : ['rgba(53, 48, 42, 0.012)', 'rgba(53, 48, 42, 0.032)'],
                },
            },
        }));
        opt.radar = Array.isArray(opt.radar) ? styledRadars : styledRadars[0];
    }

    if (seriesArr.length > 0) {
        opt.series = seriesArr.map((s: any, idx: number) => {
            const next = { ...s };
            const seriesFallbackColor = palette[idx % palette.length];

            if (next.itemStyle?.color && typeof next.itemStyle.color === 'string') {
                next.itemStyle = {
                    ...next.itemStyle,
                    color: harmonizeLigneClaireColor(next.itemStyle.color, isDark, idx),
                };
            }
            if (next.lineStyle?.color && typeof next.lineStyle.color === 'string') {
                next.lineStyle = {
                    ...next.lineStyle,
                    color: harmonizeLigneClaireColor(next.lineStyle.color, isDark, idx),
                };
            }
            if (next.areaStyle?.color && typeof next.areaStyle.color === 'string') {
                next.areaStyle = {
                    ...next.areaStyle,
                    color: harmonizeLigneClaireColor(next.areaStyle.color, isDark, idx),
                };
            }

            if (next.type === 'bar') {
                next.itemStyle = {
                    ...(next.itemStyle || {}),
                    borderColor: tokens.ink,
                    borderWidth: 1,
                    borderRadius: [2, 2, 0, 0],
                    shadowBlur: 0,
                };
            } else if (next.type === 'line') {
                next.clip = false;
                next.smooth = typeof next.smooth === 'boolean' ? next.smooth : 0.2;
                next.symbol = next.symbol || 'circle';
                next.symbolSize = next.symbolSize ?? 6;
                next.lineStyle = {
                    width: 2,
                    ...(next.lineStyle || {}),
                };
                next.itemStyle = {
                    borderColor: tokens.ink,
                    borderWidth: 1,
                    ...(next.itemStyle || {}),
                    shadowBlur: 0,
                };
                if (next.areaStyle) {
                    next.areaStyle = {
                        ...next.areaStyle,
                        opacity: Math.min(Number(next.areaStyle.opacity ?? 0.12), 0.14),
                    };
                }
            } else if (next.type === 'scatter') {
                next.clip = false;
                next.symbolSize = next.symbolSize ?? 10;
                next.itemStyle = {
                    ...(next.itemStyle || {}),
                    borderColor: tokens.ink,
                    borderWidth: 1,
                    opacity: 0.88,
                    shadowBlur: 0,
                    shadowOffsetY: 0,
                    shadowColor: 'transparent',
                };
            } else if (next.type === 'pie') {
                if (!next.radius) {
                    next.radius = ['38%', '66%'];
                    next.center = ['50%', '50%'];
                }
                next.itemStyle = {
                    ...(next.itemStyle || {}),
                    borderColor: tokens.ink,
                    borderWidth: 1,
                    borderRadius: 2,
                    shadowBlur: 0,
                    shadowColor: 'transparent',
                };
                next.label = {
                    color: tokens.textSecondary,
                    fontFamily: sansFont,
                    fontSize: 11,
                    fontWeight: 500,
                    ...(next.label || {}),
                };
                next.labelLine = {
                    lineStyle: { color: tokens.inkSubtle, width: 1 },
                    ...(next.labelLine || {}),
                };
            } else if (next.type === 'radar') {
                next.symbol = next.symbol || 'circle';
                next.symbolSize = next.symbolSize ?? 5;
                next.lineStyle = {
                    width: 2,
                    ...(next.lineStyle || {}),
                };
                next.itemStyle = {
                    borderColor: tokens.ink,
                    borderWidth: 1,
                    ...(next.itemStyle || {}),
                    shadowBlur: 0,
                };
                next.areaStyle = {
                    opacity: 0.13,
                    ...(next.areaStyle || {}),
                };
                if (!next.color && !opt.color?.length) {
                    next.itemStyle.color = seriesFallbackColor;
                }
            }

            return next;
        });
    }

    return opt;
}

/**
 * Delicate hairline Ligne Claire geometric ornaments for cover sheets (HubAuth / ShareView).
 */
export const LIGNE_CLAIRE_ORNAMENTS = {
    cornerTickSvg: `<svg viewBox="0 0 18 18" fill="none" xmlns="http://www.w3.org/2000/svg"><path d="M2 15V2H15" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/></svg>`,
    registrationMarkSvg: `<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><circle cx="12" cy="12" r="5.5" stroke="currentColor" stroke-width="1.25"/><path d="M12 3V7.5M12 16.5V21M3 12H7.5M16.5 12H21" stroke="currentColor" stroke-width="1.25" stroke-linecap="square"/></svg>`,
    clockworkEmblemSvg: `<svg viewBox="0 0 40 40" fill="none" xmlns="http://www.w3.org/2000/svg"><circle cx="20" cy="20" r="16" stroke="currentColor" stroke-width="1.5"/><circle cx="20" cy="20" r="9.5" stroke="currentColor" stroke-width="1.25" stroke-dasharray="12 6"/><circle cx="20" cy="20" r="3.5" fill="currentColor"/><path d="M20 4V7.5M20 32.5V36M4 20H7.5M32.5 20H36" stroke="currentColor" stroke-width="1.25"/></svg>`,
} as const;
