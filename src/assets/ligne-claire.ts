// src/assets/ligne-claire.ts
// Ligne Claire (欧漫清晰线条 · Hergé / Moebius / Tintin / Sable)
// Design tokens, flat archival palette, ECharts theme helper, and geometric comic ornaments.

export interface LigneClaireTokens {
    canvas: string;
    surface: string;
    surfaceAlt: string;
    recessed: string;
    ink: string;
    inkStrong: string;
    inkSubtle: string;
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
        canvas: '#F4EFE4',
        surface: '#FFFDF8',
        surfaceAlt: '#F9F5EB',
        recessed: '#EAE2D2',
        ink: '#18181B',
        inkStrong: '#18181B',
        inkSubtle: '#C9C0AC',
        shadowInk: '#18181B',
        text: '#18181B',
        textSecondary: '#3E3B36',
        muted: '#57534E',
        cobalt: '#2558A8',
        cobaltSoft: '#E3ECF8',
        vermilion: '#D14932',
        vermilionSoft: '#FBE6E1',
        ochre: '#D99429',
        ochreSoft: '#FBF0D9',
        sage: '#27855E',
        sageSoft: '#E0F2EA',
        plum: '#6B5597',
        plumSoft: '#EEE9F7',
        teal: '#2A8C96',
        tealSoft: '#E0F1F3',
        gridLine: '#CFC6B3',
        axisLine: '#18181B',
    },
    dark: {
        canvas: '#141821',
        surface: '#1D2330',
        surfaceAlt: '#232A3A',
        recessed: '#10141C',
        ink: '#D8CEBC',
        inkStrong: '#EAE3D2',
        inkSubtle: '#3E475B',
        shadowInk: '#090B10',
        text: '#F4EFE4',
        textSecondary: '#D4CEC2',
        muted: '#A39E93',
        cobalt: '#5B93E6',
        cobaltSoft: '#1B2A42',
        vermilion: '#EF6F59',
        vermilionSoft: '#381F20',
        ochre: '#EBB04D',
        ochreSoft: '#332A18',
        sage: '#42B883',
        sageSoft: '#163027',
        plum: '#9B85C9',
        plumSoft: '#27223B',
        teal: '#4AB3BD',
        tealSoft: '#162E33',
        gridLine: '#333C4F',
        axisLine: '#D8CEBC',
    },
};

export const LIGNE_CLAIRE_CHART_PALETTE: Record<'light' | 'dark', readonly string[]> = {
    light: ['#2558A8', '#D14932', '#27855E', '#D99429', '#6B5597', '#2A8C96'],
    dark: ['#5B93E6', '#EF6F59', '#42B883', '#EBB04D', '#9B85C9', '#4AB3BD'],
};

/** Route dossier plate numbers for comic-strip architectural headers */
export const LC_ROUTE_PLATES: Record<string, { code: string; subtitle: string }> = {
    '/': { code: 'PL.01', subtitle: 'DOSSIER OVERVIEW' },
    '/history': { code: 'PL.02', subtitle: 'MATCH CHRONICLE' },
    '/compare': { code: 'PL.03', subtitle: 'MULTI-AGENT BENCHMARK' },
    '/plugins': { code: 'PL.04', subtitle: 'ATELIER WORKSHOP' },
    '/settings': { code: 'PL.05', subtitle: 'CONTROL CALIBRATION' },
};

export function getRoutePlate(path: string): { code: string; subtitle: string } {
    if (path.startsWith('/plugins/editor')) {
        return { code: 'PL.04B', subtitle: 'BLUEPRINT ENGINE' };
    }
    return LC_ROUTE_PLATES[path] || { code: 'PL.00', subtitle: 'ORIANNA ARCHIVE' };
}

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
 * into flat archival Ligne Claire inks while leaving custom bespoke colors untouched.
 */
const LEGACY_COLOR_BUCKETS: Record<string, keyof Pick<LigneClaireTokens, 'cobalt' | 'vermilion' | 'sage' | 'ochre' | 'plum' | 'teal'>> = {
    '#3b82f6': 'cobalt',
    '#2563eb': 'cobalt',
    '#6366f1': 'cobalt',
    '#4f46e5': 'cobalt',
    '#0ea5e9': 'cobalt',
    '#38bdf8': 'cobalt',
    '#ef4444': 'vermilion',
    '#dc2626': 'vermilion',
    '#f43f5e': 'vermilion',
    '#e11d48': 'vermilion',
    '#ec4899': 'vermilion',
    '#10b981': 'sage',
    '#059669': 'sage',
    '#22c55e': 'sage',
    '#16a34a': 'sage',
    '#f59e0b': 'ochre',
    '#d97706': 'ochre',
    '#eab308': 'ochre',
    '#8b5cf6': 'plum',
    '#7c3aed': 'plum',
    '#a855f7': 'plum',
    '#14b8a6': 'teal',
    '#06b6d4': 'teal',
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
 * Safe deep clone for ECharts option trees that preserves formatter functions
 * (unlike JSON.parse(JSON.stringify(...)), which silently drops function callbacks).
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
 * Applies uniform Ligne Claire visual treatment to any ECharts option object:
 * - Flat archival palette (never glossy gradients)
 * - Crisp ink borders on bars, pie slices, scatter dots, and tooltips
 * - Clean dashed drafting gridlines and solid ink axis rules
 * - Zero Gaussian blur / drop shadow glow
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
            borderWidth: 2,
            borderRadius: 6,
            padding: [8, 12],
            textStyle: {
                color: tokens.text,
                fontFamily: sansFont,
                fontSize: 12,
                fontWeight: 600,
                ...(cleanTooltip.textStyle || {}),
            },
            extraCssText: `box-shadow: 3px 3px 0px ${tokens.shadowInk}; backdrop-filter: none;`,
        };
        if (opt.tooltip.axisPointer) {
            opt.tooltip.axisPointer = {
                ...opt.tooltip.axisPointer,
                lineStyle: {
                    color: tokens.ink,
                    width: 1.5,
                    type: 'dashed',
                    ...(opt.tooltip.axisPointer.lineStyle || {}),
                },
                crossStyle: {
                    color: tokens.ink,
                    width: 1.5,
                    type: 'dashed',
                    ...(opt.tooltip.axisPointer.crossStyle || {}),
                },
                label: {
                    backgroundColor: tokens.ink,
                    color: isDark ? tokens.canvas : tokens.surface,
                    fontFamily: monoFont,
                    fontWeight: 700,
                    borderRadius: 4,
                    ...(opt.tooltip.axisPointer.label || {}),
                },
            };
        }
    }

    if (opt.legend) {
        const legends = Array.isArray(opt.legend) ? opt.legend : [opt.legend];
        legends.forEach((leg: any) => {
            leg.icon = leg.icon === 'circle' || !leg.icon ? 'roundRect' : leg.icon;
            leg.itemWidth = leg.itemWidth ?? 12;
            leg.itemHeight = leg.itemHeight ?? 8;
            leg.itemGap = leg.itemGap ?? 14;
            leg.textStyle = {
                ...(leg.textStyle || {}),
                color: tokens.muted,
                fontFamily: sansFont,
                fontSize: 11,
                fontWeight: 700,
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
        opt.grid = { top: 36, bottom: 28, left: 16, right: 18, containLabel: true, ...opt.grid };

        const applyAxisStyle = (axisObj: any, isYAxis: boolean) => {
            if (!axisObj) return;
            const axes = Array.isArray(axisObj) ? axisObj : [axisObj];
            axes.forEach((a: any) => {
                a.axisLabel = {
                    ...(a.axisLabel || {}),
                    color: tokens.muted,
                    fontFamily: monoFont,
                    fontSize: 11,
                    fontWeight: 600,
                };
                a.axisLine = {
                    show: true,
                    ...(a.axisLine || {}),
                    lineStyle: {
                        ...(a.axisLine?.lineStyle || {}),
                        color: tokens.axisLine,
                        width: 1.5,
                    },
                };
                a.axisTick = {
                    show: !isYAxis,
                    alignWithLabel: true,
                    length: 4,
                    lineStyle: { color: tokens.axisLine, width: 1.5 },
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
                        color: tokens.text,
                        fontFamily: sansFont,
                        fontWeight: 700,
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
            radius: '52%',
            center: ['50%', '48%'],
            shape: 'polygon',
            axisNameGap: 6,
            ...r,
            axisName: {
                fontSize: 10.5,
                fontWeight: 700,
                width: 56,
                overflow: 'break',
                ...(r.axisName || {}),
                color: tokens.text,
                fontFamily: sansFont,
            },
            axisLine: {
                ...(r.axisLine || {}),
                lineStyle: {
                    ...(r.axisLine?.lineStyle || {}),
                    color: tokens.inkSubtle,
                    width: 1.5,
                },
            },
            splitLine: {
                ...(r.splitLine || {}),
                lineStyle: {
                    ...(r.splitLine?.lineStyle || {}),
                    color: tokens.gridLine,
                    width: 1.25,
                    type: 'dashed',
                },
            },
            splitArea: {
                show: true,
                areaStyle: {
                    color: isDark
                        ? ['rgba(216, 206, 188, 0.02)', 'rgba(216, 206, 188, 0.055)']
                        : ['rgba(24, 24, 27, 0.015)', 'rgba(24, 24, 27, 0.045)'],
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
                    borderWidth: 1.5,
                    borderRadius: [3, 3, 0, 0],
                    shadowBlur: 0,
                };
            } else if (next.type === 'line') {
                next.clip = false;
                next.smooth = typeof next.smooth === 'boolean' ? next.smooth : 0.2;
                next.symbol = next.symbol || 'circle';
                next.symbolSize = next.symbolSize ?? 7;
                next.lineStyle = {
                    width: 2.5,
                    ...(next.lineStyle || {}),
                };
                next.itemStyle = {
                    borderColor: tokens.ink,
                    borderWidth: 1.5,
                    ...(next.itemStyle || {}),
                    shadowBlur: 0,
                };
                if (next.areaStyle) {
                    next.areaStyle = {
                        ...next.areaStyle,
                        opacity: Math.min(Number(next.areaStyle.opacity ?? 0.16), 0.18),
                    };
                }
            } else if (next.type === 'scatter') {
                next.clip = false;
                next.symbolSize = next.symbolSize ?? 11;
                next.itemStyle = {
                    ...(next.itemStyle || {}),
                    borderColor: tokens.ink,
                    borderWidth: 1.5,
                    opacity: 0.92,
                    shadowBlur: 0,
                    shadowOffsetY: 0,
                    shadowColor: 'transparent',
                };
            } else if (next.type === 'pie') {
                if (!next.radius) {
                    next.radius = ['38%', '68%'];
                    next.center = ['50%', '50%'];
                }
                next.itemStyle = {
                    ...(next.itemStyle || {}),
                    borderColor: tokens.ink,
                    borderWidth: 2,
                    borderRadius: 3,
                    shadowBlur: 0,
                    shadowColor: 'transparent',
                };
                next.label = {
                    color: tokens.text,
                    fontFamily: sansFont,
                    fontSize: 11,
                    fontWeight: 700,
                    ...(next.label || {}),
                };
                next.labelLine = {
                    lineStyle: { color: tokens.ink, width: 1.25 },
                    ...(next.labelLine || {}),
                };
            } else if (next.type === 'radar') {
                next.symbol = next.symbol || 'circle';
                next.symbolSize = next.symbolSize ?? 6;
                next.lineStyle = {
                    width: 2.25,
                    ...(next.lineStyle || {}),
                };
                next.itemStyle = {
                    borderColor: tokens.ink,
                    borderWidth: 1.5,
                    ...(next.itemStyle || {}),
                    shadowBlur: 0,
                };
                next.areaStyle = {
                    opacity: 0.14,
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
 * Clean geometric Ligne Claire SVG ornaments & drafting stamps
 * (uniform stroke widths, zero gradients, zero blur).
 */
export const LIGNE_CLAIRE_ORNAMENTS = {
    cornerTickSvg: `<svg viewBox="0 0 18 18" fill="none" xmlns="http://www.w3.org/2000/svg"><path d="M2 16V2H16" stroke="currentColor" stroke-width="2.5" stroke-linecap="square"/><circle cx="7" cy="7" r="1.5" fill="currentColor"/></svg>`,
    registrationMarkSvg: `<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><circle cx="12" cy="12" r="6" stroke="currentColor" stroke-width="2"/><path d="M12 2V7M12 17V22M2 12H7M17 12H22" stroke="currentColor" stroke-width="2" stroke-linecap="square"/></svg>`,
    clockworkEmblemSvg: `<svg viewBox="0 0 40 40" fill="none" xmlns="http://www.w3.org/2000/svg"><circle cx="20" cy="20" r="16" stroke="currentColor" stroke-width="2.5"/><circle cx="20" cy="20" r="9.5" stroke="currentColor" stroke-width="2" stroke-dasharray="14 6"/><circle cx="20" cy="20" r="4" fill="currentColor"/><path d="M20 4V8M20 32V36M4 20H8M32 20H36" stroke="currentColor" stroke-width="2"/></svg>`,
} as const;
