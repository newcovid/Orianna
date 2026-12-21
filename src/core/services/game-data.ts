// src/core/services/game-data.ts
// Unified static game metadata & icon service (Data Dragon + CommunityDragon)
// with persistent IndexedDB caching (localStorage fallback) and non-blocking background revalidation.

import { ref } from 'vue';
import { LeagueSgpApi } from '../api/sgp';

const DEFAULT_DDRAGON_VERSION = '26.24.1';
const CDRAGON_BASE = 'https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global';

const IDB_NAME = 'orianna_game_data_cache_v1';
const IDB_STORE = 'kv';
const IDB_KEY = 'snapshot';
const LS_FALLBACK_KEY = 'orianna_game_data_cache_v1';
const CACHE_SCHEMA_VERSION = 1;
const CACHE_TTL_MS = 24 * 60 * 60 * 1000; // 24 hours
const VERSION_TIMEOUT_MS = 8_000;
const ASSET_TIMEOUT_MS = 12_000;

export interface GameAssetOption {
    id: number;
    name: string;
    icon?: string;
    tier?: number;
}

interface CompactItemEntry {
    name: string;
}

interface CompactChampionEntry {
    key: string;
    id?: string;
    name: string;
}

interface CompactSpellEntry {
    key: string;
    name: string;
    image?: { full?: string };
}

interface CompactPerkEntry {
    name: string;
    iconPath?: string;
}

interface CompactAugmentEntry {
    name: string;
    iconPath?: string;
    tier: number;
}

interface GameDataCacheSnapshot {
    schemaVersion: number;
    version: string;
    fetchedAt: number;
    items: Record<string, CompactItemEntry>;
    champions: Record<string, CompactChampionEntry>;
    spells: Record<string, CompactSpellEntry>;
    runeIcons: Record<string, string>;
    perks: Record<string, CompactPerkEntry>;
    augments: Record<string, CompactAugmentEntry>;
    championList: GameAssetOption[];
    itemList: GameAssetOption[];
    augmentList: GameAssetOption[];
}

async function fetchWithTimeout(url: string, timeoutMs: number): Promise<Response | null> {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), timeoutMs);
    try {
        return await fetch(url, { signal: controller.signal });
    } catch {
        return null;
    } finally {
        clearTimeout(timer);
    }
}

function openCacheDb(): Promise<IDBDatabase | null> {
    if (typeof indexedDB === 'undefined') return Promise.resolve(null);
    return new Promise((resolve) => {
        try {
            const req = indexedDB.open(IDB_NAME, 1);
            req.onupgradeneeded = () => {
                const db = req.result;
                if (!db.objectStoreNames.contains(IDB_STORE)) {
                    db.createObjectStore(IDB_STORE);
                }
            };
            req.onsuccess = () => resolve(req.result);
            req.onerror = () => resolve(null);
            req.onblocked = () => resolve(null);
        } catch {
            resolve(null);
        }
    });
}

async function readIdbSnapshot(): Promise<GameDataCacheSnapshot | null> {
    const db = await openCacheDb();
    if (!db) return null;
    return new Promise((resolve) => {
        try {
            const tx = db.transaction(IDB_STORE, 'readonly');
            const store = tx.objectStore(IDB_STORE);
            const req = store.get(IDB_KEY);
            req.onsuccess = () => {
                db.close();
                resolve((req.result as GameDataCacheSnapshot) || null);
            };
            req.onerror = () => {
                db.close();
                resolve(null);
            };
        } catch {
            try { db.close(); } catch { /* ignore */ }
            resolve(null);
        }
    });
}

async function writeIdbSnapshot(snapshot: GameDataCacheSnapshot): Promise<boolean> {
    const db = await openCacheDb();
    if (!db) return false;
    return new Promise((resolve) => {
        try {
            const tx = db.transaction(IDB_STORE, 'readwrite');
            const store = tx.objectStore(IDB_STORE);
            store.put(snapshot, IDB_KEY);
            tx.oncomplete = () => {
                db.close();
                resolve(true);
            };
            tx.onerror = () => {
                db.close();
                resolve(false);
            };
            tx.onabort = () => {
                db.close();
                resolve(false);
            };
        } catch {
            try { db.close(); } catch { /* ignore */ }
            resolve(false);
        }
    });
}

function readLocalStorageSnapshot(): GameDataCacheSnapshot | null {
    try {
        const raw = localStorage.getItem(LS_FALLBACK_KEY);
        if (!raw) return null;
        return JSON.parse(raw) as GameDataCacheSnapshot;
    } catch {
        return null;
    }
}

function writeLocalStorageSnapshot(snapshot: GameDataCacheSnapshot): void {
    try {
        localStorage.setItem(LS_FALLBACK_KEY, JSON.stringify(snapshot));
    } catch {
        // Ignore quota errors in fallback storage
    }
}

function isValidSnapshot(snapshot: unknown): snapshot is GameDataCacheSnapshot {
    if (!snapshot || typeof snapshot !== 'object') return false;
    const s = snapshot as GameDataCacheSnapshot;
    if (s.schemaVersion !== CACHE_SCHEMA_VERSION) return false;
    if (typeof s.version !== 'string' || !s.version) return false;
    if (typeof s.fetchedAt !== 'number') return false;
    const hasChampions = s.champions && Object.keys(s.champions).length > 0;
    const hasItems = s.items && Object.keys(s.items).length > 0;
    return Boolean(hasChampions || hasItems);
}

const CHAMPION_ALIAS_SYNONYMS: Record<string, string> = {
    wukong: 'monkeyking',
    renataglasc: 'renata',
    nunuwillump: 'nunu',
};

function normalizeChampionAlias(raw: string): string {
    const cleaned = raw.trim().toLowerCase().replace(/[^a-z0-9]/g, '');
    return CHAMPION_ALIAS_SYNONYMS[cleaned] || cleaned;
}

class GameDataService {
    public isReady = false;
    private readonly _revision = ref(0);
    private initPromise: Promise<void> | null = null;
    private isRevalidating = false;
    private _version = DEFAULT_DDRAGON_VERSION;
    private _fetchedAt = 0;

    private items: Record<string, CompactItemEntry> = {};
    private champions: Record<string, CompactChampionEntry> = {};
    private championsByAlias: Record<string, string> = {};
    private spells: Record<string, CompactSpellEntry> = {};
    private runeIcons: Record<string, string> = {};
    private perks: Record<string, CompactPerkEntry> = {};
    private augments: Record<string, CompactAugmentEntry> = {};

    private championList: GameAssetOption[] = [];
    private itemList: GameAssetOption[] = [];
    private augmentList: GameAssetOption[] = [];

    public get version(): string {
        void this._revision.value;
        return this._version;
    }

    public get revision(): number {
        return this._revision.value;
    }

    public async init(): Promise<void> {
        if (this.isReady) return;
        if (this.initPromise) return this.initPromise;

        this.initPromise = this._initWithCache();
        return this.initPromise;
    }

    private rebuildChampionAliasIndex(): void {
        const aliasMap: Record<string, string> = {};
        for (const entry of Object.values(this.champions)) {
            if (!entry?.name) continue;
            if (entry.id) {
                const norm = normalizeChampionAlias(entry.id);
                if (norm) aliasMap[norm] = entry.name;
            }
        }
        this.championsByAlias = aliasMap;
    }

    private hydrateFromSnapshot(snapshot: GameDataCacheSnapshot): void {
        this._version = snapshot.version || DEFAULT_DDRAGON_VERSION;
        this._fetchedAt = snapshot.fetchedAt || 0;
        this.items = snapshot.items || {};
        this.champions = snapshot.champions || {};
        this.rebuildChampionAliasIndex();
        this.spells = snapshot.spells || {};
        this.runeIcons = snapshot.runeIcons || {};
        this.perks = snapshot.perks || {};
        this.augments = snapshot.augments || {};
        this.championList = Array.isArray(snapshot.championList) ? snapshot.championList : [];
        this.itemList = Array.isArray(snapshot.itemList) ? snapshot.itemList : [];
        this.augmentList = Array.isArray(snapshot.augmentList) ? snapshot.augmentList : [];

        LeagueSgpApi.setClientVersion(this._version);
        this.isReady = true;
        this._revision.value++;
    }

    private async _initWithCache(): Promise<void> {
        // 1. Instant local hydration from IndexedDB (fallback localStorage) — zero network wait.
        const cached = (await readIdbSnapshot()) || readLocalStorageSnapshot();
        if (isValidSnapshot(cached)) {
            this.hydrateFromSnapshot(cached);
            if (import.meta.env.DEV) {
                console.log(`[GameData Service] 已从本地缓存秒级加载字典 (DDragon ${this._version})`);
            }
            // Silently check for patch updates or stale (>24h) cache in the background.
            void this._revalidateInBackground(cached.fetchedAt);
            return;
        }

        // 2. Cold start (no cache yet): fetch from CDN and persist for future instant boots.
        await this._fetchAndPersist();
        this.isReady = true;
        this._revision.value++;
    }

    private async _revalidateInBackground(cachedFetchedAt: number): Promise<void> {
        if (this.isRevalidating) return;
        this.isRevalidating = true;
        try {
            const latestVersion = await this._fetchLatestDdragonVersion();
            const versionChanged = Boolean(latestVersion && latestVersion !== this._version);
            const cacheExpired = Date.now() - cachedFetchedAt > CACHE_TTL_MS;

            if (!versionChanged && !cacheExpired) {
                return;
            }

            if (import.meta.env.DEV) {
                console.log(
                    `[GameData Service] 后台静默更新字典 (原因: ${
                        versionChanged ? `版本 ${this._version} -> ${latestVersion}` : '缓存超过 24 小时'
                    })`
                );
            }
            await this._fetchAndPersist(latestVersion || this._version);
        } catch (err) {
            if (import.meta.env.DEV) {
                console.warn('[GameData Service] 后台静默校验失败，继续使用缓存:', err);
            }
        } finally {
            this.isRevalidating = false;
        }
    }

    private async _fetchLatestDdragonVersion(): Promise<string | null> {
        const vRes = await fetchWithTimeout(
            'https://ddragon.leagueoflegends.com/api/versions.json',
            VERSION_TIMEOUT_MS
        );
        if (!vRes || !vRes.ok) return null;
        try {
            const versions: string[] = await vRes.json();
            if (Array.isArray(versions) && versions.length > 0 && typeof versions[0] === 'string') {
                return versions[0];
            }
        } catch {
            // Ignore malformed response
        }
        return null;
    }

    private async _fetchAndPersist(preResolvedVersion?: string): Promise<void> {
        try {
            const resolvedVersion =
                preResolvedVersion || (await this._fetchLatestDdragonVersion()) || this._version;
            this._version = resolvedVersion;
            LeagueSgpApi.setClientVersion(this._version);

            const fetchCdragon = async (pathTpl: string, label: string) => {
                const urlZh = pathTpl.replace('{lang}', 'zh_cn');
                let res = await fetchWithTimeout(urlZh, ASSET_TIMEOUT_MS);
                if (!res || !res.ok) {
                    const urlDefault = pathTpl.replace('{lang}', 'default');
                    if (import.meta.env.DEV) {
                        console.warn(`[Orianna GameData] ${label} 中文源拉取失败，回退默认源`);
                    }
                    res = await fetchWithTimeout(urlDefault, ASSET_TIMEOUT_MS);
                }
                return res;
            };

            const [itemRes, champRes, spellRes, runesRes, perksRes, cherryRes] = await Promise.all([
                fetchWithTimeout(
                    `https://ddragon.leagueoflegends.com/cdn/${this._version}/data/zh_CN/item.json`,
                    ASSET_TIMEOUT_MS
                ),
                fetchWithTimeout(
                    `https://ddragon.leagueoflegends.com/cdn/${this._version}/data/zh_CN/champion.json`,
                    ASSET_TIMEOUT_MS
                ),
                fetchWithTimeout(
                    `https://ddragon.leagueoflegends.com/cdn/${this._version}/data/zh_CN/summoner.json`,
                    ASSET_TIMEOUT_MS
                ),
                fetchWithTimeout(
                    `https://ddragon.leagueoflegends.com/cdn/${this._version}/data/zh_CN/runesReforged.json`,
                    ASSET_TIMEOUT_MS
                ),
                fetchCdragon(`${CDRAGON_BASE}/{lang}/v1/perks.json`, '通用天赋(Perks)'),
                fetchCdragon(`${CDRAGON_BASE}/{lang}/v1/cherry-augments.json`, '强化符文(Cherry)'),
            ]);

            let loadedCore = false;

            if (itemRes && itemRes.ok) {
                const itemData = await itemRes.json();
                const rawItems = itemData.data || {};
                const nextItems: Record<string, CompactItemEntry> = {};
                for (const k of Object.keys(rawItems)) {
                    nextItems[k] = { name: rawItems[k]?.name || `装备 ${k}` };
                }
                this.items = nextItems;
                this.itemList = Object.keys(this.items).map((k) => ({
                    id: Number(k),
                    name: this.items[k].name,
                    icon: this.buildItemIcon(k),
                }));
                loadedCore = true;
            }

            if (champRes && champRes.ok) {
                const champData = await champRes.json();
                const rawChamps = champData.data || {};
                const nextChamps: Record<string, CompactChampionEntry> = {};
                for (const key in rawChamps) {
                    const entry = rawChamps[key];
                    if (entry?.key) {
                        nextChamps[entry.key] = {
                            key: String(entry.key),
                            id: entry.id,
                            name: entry.name,
                        };
                    }
                }
                this.champions = nextChamps;
                this.rebuildChampionAliasIndex();
                this.championList = Object.values(this.champions)
                    .map((c) => ({
                        id: Number(c.key),
                        name: c.name,
                        icon: this.getChampionIcon(c.key),
                    }))
                    .sort((a, b) => a.name.localeCompare(b.name, 'zh-Hans-CN'));
                loadedCore = true;
            }

            if (spellRes && spellRes.ok) {
                const spellData = await spellRes.json();
                const rawSpells = spellData.data || {};
                const nextSpells: Record<string, CompactSpellEntry> = {};
                for (const key in rawSpells) {
                    const entry = rawSpells[key];
                    if (entry?.key) {
                        nextSpells[entry.key] = {
                            key: String(entry.key),
                            name: entry.name,
                            image: entry.image?.full ? { full: entry.image.full } : undefined,
                        };
                    }
                }
                this.spells = nextSpells;
            }

            if (runesRes && runesRes.ok) {
                const runesData = await runesRes.json();
                if (Array.isArray(runesData)) {
                    const nextRuneIcons: Record<string, string> = {};
                    for (const tree of runesData) {
                        nextRuneIcons[String(tree.id)] = tree.icon;
                        for (const slot of tree.slots || []) {
                            for (const rune of slot.runes || []) {
                                nextRuneIcons[String(rune.id)] = rune.icon;
                            }
                        }
                    }
                    this.runeIcons = nextRuneIcons;
                }
            }

            if (perksRes && perksRes.ok) {
                const perksData = await perksRes.json();
                if (Array.isArray(perksData)) {
                    const nextPerks: Record<string, CompactPerkEntry> = {};
                    for (const perk of perksData) {
                        nextPerks[String(perk.id)] = { name: perk.name, iconPath: perk.iconPath };
                    }
                    this.perks = nextPerks;
                }
            }

            if (cherryRes && cherryRes.ok) {
                const cherryData = await cherryRes.json();
                if (Array.isArray(cherryData)) {
                    const nextAugments: Record<string, CompactAugmentEntry> = {};
                    for (const aug of cherryData) {
                        const sid = String(aug.id);
                        const realName = aug.nameTRA || aug.name || `未知符文${sid}`;
                        const realIcon = aug.augmentSmallIconPath || aug.iconPath;

                        let realTier = 0;
                        if (aug.rarity === 'kPrismatic') realTier = 3;
                        else if (aug.rarity === 'kGold') realTier = 2;
                        else if (aug.rarity === 'kSilver') realTier = 1;
                        else realTier = aug.tier || 0;

                        nextAugments[sid] = { name: realName, iconPath: realIcon, tier: realTier };
                    }
                    this.augments = nextAugments;
                    this.augmentList = Object.keys(this.augments)
                        .map((id) => ({
                            id: Number(id),
                            name: this.augments[id].name,
                            tier: this.augments[id].tier,
                            icon: this.buildAugmentIcon(id),
                        }))
                        .sort((a, b) => (b.tier || 0) - (a.tier || 0));
                }
            }

            if (loadedCore) {
                this._fetchedAt = Date.now();
                this._revision.value++;
                await this._persistSnapshot();
                if (import.meta.env.DEV) {
                    console.log(`[GameData Service] 已加载并缓存本地化字典 (DDragon ${this._version})`);
                }
            }
        } catch (error) {
            console.error('[GameData Service] 静态字典加载失败:', error);
        }
    }

    private async _persistSnapshot(): Promise<void> {
        const snapshot: GameDataCacheSnapshot = {
            schemaVersion: CACHE_SCHEMA_VERSION,
            version: this._version,
            fetchedAt: this._fetchedAt || Date.now(),
            items: this.items,
            champions: this.champions,
            spells: this.spells,
            runeIcons: this.runeIcons,
            perks: this.perks,
            augments: this.augments,
            championList: this.championList,
            itemList: this.itemList,
            augmentList: this.augmentList,
        };

        const wroteIdb = await writeIdbSnapshot(snapshot);
        if (!wroteIdb) {
            writeLocalStorageSnapshot(snapshot);
        } else {
            // Remove fallback key if IndexedDB succeeded so we don't occupy localStorage unnecessarily
            try {
                localStorage.removeItem(LS_FALLBACK_KEY);
            } catch {
                // Ignore
            }
        }
    }

    private buildItemIcon(id: string | number): string {
        return `https://ddragon.leagueoflegends.com/cdn/${this._version}/img/item/${id}.png`;
    }

    private buildAugmentIcon(id: string | number): string | undefined {
        const path = this.augments[String(id)]?.iconPath;
        if (!path) return undefined;
        return path.toLowerCase().replace('/lol-game-data/assets/', `${CDRAGON_BASE}/default/`);
    }

    public getItemName(id: string | number): string {
        void this._revision.value;
        return this.items[String(id)]?.name || `装备 ${id}`;
    }

    public getChampionName(id: string | number): string {
        void this._revision.value;
        return this.champions[String(id)]?.name || `英雄 ${id}`;
    }

    public findChampionName(
        id?: string | number | null,
        alias?: string | null
    ): string | null {
        void this._revision.value;
        if (id !== null && id !== undefined && id !== '' && Number(id) > 0) {
            const byId = this.champions[String(id)]?.name;
            if (byId) return byId;
        }
        if (alias && alias.trim()) {
            const norm = normalizeChampionAlias(alias);
            if (norm) {
                const byAlias = this.championsByAlias[norm];
                if (byAlias) return byAlias;
                if (norm.startsWith('jade')) {
                    const stripped = this.championsByAlias[norm.slice(4)];
                    if (stripped) return stripped;
                }
            }
        }
        return null;
    }

    public getSpellName(id: string | number): string {
        void this._revision.value;
        return this.spells[String(id)]?.name || `技能 ${id}`;
    }

    public getAugmentName(id: string | number): string {
        void this._revision.value;
        return this.augments[String(id)]?.name || `符文 ${id}`;
    }

    public getChampionIcon(id: string | number): string {
        return `${CDRAGON_BASE}/default/v1/champion-icons/${id}.png`;
    }

    public getItemIcon(id: string | number): string {
        void this._revision.value;
        return this.buildItemIcon(id);
    }

    public getSpellIcon(id: string | number): string {
        void this._revision.value;
        const full = this.spells[String(id)]?.image?.full;
        if (!full) return '';
        return `https://ddragon.leagueoflegends.com/cdn/${this._version}/img/spell/${full}`;
    }

    public getPerkIcon(id: string | number): string {
        void this._revision.value;
        const path = this.runeIcons[String(id)];
        if (path) {
            return `https://ddragon.leagueoflegends.com/cdn/img/${path}`;
        }
        const cPath = this.perks[String(id)]?.iconPath;
        if (!cPath) return '';
        return cPath.toLowerCase().replace('/lol-game-data/assets/', `${CDRAGON_BASE}/default/`);
    }

    public getProfileIcon(id: string | number): string {
        void this._revision.value;
        return `https://ddragon.leagueoflegends.com/cdn/${this._version}/img/profileicon/${id || 0}.png`;
    }

    public getAugmentIcon(id: string | number): string | undefined {
        void this._revision.value;
        return this.buildAugmentIcon(id);
    }

    public getAugmentTier(id: string | number): number {
        void this._revision.value;
        return this.augments[String(id)]?.tier || 0;
    }

    public getChampionList(): GameAssetOption[] {
        void this._revision.value;
        return this.championList;
    }

    public getItemList(): GameAssetOption[] {
        void this._revision.value;
        return this.itemList;
    }

    public getAugmentList(): GameAssetOption[] {
        void this._revision.value;
        return this.augmentList;
    }
}

export const gameDataService = new GameDataService();
