// src/core/services/game-data.ts
// Unified static game metadata & icon service (Data Dragon 26.x + CommunityDragon).
// Replaces duplicate DDragon fetches in MatchHistory.vue and static 14.13.1 champion.json imports.

const DEFAULT_DDRAGON_VERSION = '26.24.1';
const CDRAGON_BASE = 'https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global';

export interface GameAssetOption {
    id: number;
    name: string;
    icon?: string;
    tier?: number;
}

class GameDataService {
    public isReady = false;
    private initPromise: Promise<void> | null = null;
    private _version = DEFAULT_DDRAGON_VERSION;

    private items: Record<string, any> = {};
    private champions: Record<string, any> = {};
    private spells: Record<string, any> = {};
    private runeIcons: Record<string, string> = {};
    private perks: Record<string, any> = {};
    private augments: Record<string, any> = {};

    private championList: GameAssetOption[] = [];
    private itemList: GameAssetOption[] = [];
    private augmentList: GameAssetOption[] = [];

    public get version(): string {
        return this._version;
    }

    public async init(): Promise<void> {
        if (this.isReady) return;
        if (this.initPromise) return this.initPromise;

        this.initPromise = this._loadAll();
        return this.initPromise;
    }

    private async _loadAll(): Promise<void> {
        try {
            const vRes = await fetch('https://ddragon.leagueoflegends.com/api/versions.json').catch(() => null);
            if (vRes && vRes.ok) {
                const versions: string[] = await vRes.json();
                if (Array.isArray(versions) && versions.length > 0) {
                    this._version = versions[0];
                }
            }

            const fetchCdragon = async (pathTpl: string, label: string) => {
                const urlZh = pathTpl.replace('{lang}', 'zh_cn');
                let res = await fetch(urlZh).catch(() => null);
                if (!res || !res.ok) {
                    const urlDefault = pathTpl.replace('{lang}', 'default');
                    console.warn(`[Orianna GameData] ${label} 中文源拉取失败，回退默认源`);
                    res = await fetch(urlDefault).catch(() => null);
                }
                return res;
            };

            const [itemRes, champRes, spellRes, runesRes, perksRes, cherryRes] = await Promise.all([
                fetch(`https://ddragon.leagueoflegends.com/cdn/${this._version}/data/zh_CN/item.json`).catch(() => null),
                fetch(`https://ddragon.leagueoflegends.com/cdn/${this._version}/data/zh_CN/champion.json`).catch(() => null),
                fetch(`https://ddragon.leagueoflegends.com/cdn/${this._version}/data/zh_CN/summoner.json`).catch(() => null),
                fetch(`https://ddragon.leagueoflegends.com/cdn/${this._version}/data/zh_CN/runesReforged.json`).catch(() => null),
                fetchCdragon(`${CDRAGON_BASE}/{lang}/v1/perks.json`, '通用天赋(Perks)'),
                fetchCdragon(`${CDRAGON_BASE}/{lang}/v1/cherry-augments.json`, '强化符文(Cherry)'),
            ]);

            if (itemRes && itemRes.ok) {
                const itemData = await itemRes.json();
                this.items = itemData.data || {};
                this.itemList = Object.keys(this.items).map((k) => ({
                    id: Number(k),
                    name: this.items[k].name,
                    icon: this.getItemIcon(k),
                }));
            }

            if (champRes && champRes.ok) {
                const champData = await champRes.json();
                for (const key in champData.data) {
                    this.champions[champData.data[key].key] = champData.data[key];
                }
                this.championList = Object.values(this.champions)
                    .map((c: any) => ({
                        id: Number(c.key),
                        name: c.name,
                        icon: this.getChampionIcon(c.key),
                    }))
                    .sort((a, b) => a.name.localeCompare(b.name, 'zh-Hans-CN'));
            }

            if (spellRes && spellRes.ok) {
                const spellData = await spellRes.json();
                for (const key in spellData.data) {
                    this.spells[spellData.data[key].key] = spellData.data[key];
                }
            }

            if (runesRes && runesRes.ok) {
                const runesData = await runesRes.json();
                if (Array.isArray(runesData)) {
                    for (const tree of runesData) {
                        this.runeIcons[String(tree.id)] = tree.icon;
                        for (const slot of tree.slots || []) {
                            for (const rune of slot.runes || []) {
                                this.runeIcons[String(rune.id)] = rune.icon;
                            }
                        }
                    }
                }
            }

            if (perksRes && perksRes.ok) {
                const perksData = await perksRes.json();
                if (Array.isArray(perksData)) {
                    for (const perk of perksData) {
                        this.perks[String(perk.id)] = { name: perk.name, iconPath: perk.iconPath };
                    }
                }
            }

            if (cherryRes && cherryRes.ok) {
                const cherryData = await cherryRes.json();
                if (Array.isArray(cherryData)) {
                    for (const aug of cherryData) {
                        const sid = String(aug.id);
                        const realName = aug.nameTRA || aug.name || `未知符文${sid}`;
                        const realIcon = aug.augmentSmallIconPath || aug.iconPath;

                        let realTier = 0;
                        if (aug.rarity === 'kPrismatic') realTier = 3;
                        else if (aug.rarity === 'kGold') realTier = 2;
                        else if (aug.rarity === 'kSilver') realTier = 1;
                        else realTier = aug.tier || 0;

                        this.augments[sid] = { name: realName, iconPath: realIcon, tier: realTier };
                    }
                }

                this.augmentList = Object.keys(this.augments)
                    .map((id) => ({
                        id: Number(id),
                        name: this.augments[id].name,
                        tier: this.augments[id].tier,
                        icon: this.getAugmentIcon(id),
                    }))
                    .sort((a, b) => (b.tier || 0) - (a.tier || 0));
            }

            this.isReady = true;
            console.log(`[GameData Service] 已加载本地化字典 (DDragon ${this._version})`);
        } catch (error) {
            console.error('[GameData Service] 静态字典加载失败:', error);
            this.isReady = true;
        }
    }

    public getItemName(id: string | number): string {
        return this.items[String(id)]?.name || `装备 ${id}`;
    }

    public getChampionName(id: string | number): string {
        return this.champions[String(id)]?.name || `英雄 ${id}`;
    }

    public getSpellName(id: string | number): string {
        return this.spells[String(id)]?.name || `技能 ${id}`;
    }

    public getAugmentName(id: string | number): string {
        return this.augments[String(id)]?.name || `符文 ${id}`;
    }

    public getChampionIcon(id: string | number): string {
        return `${CDRAGON_BASE}/default/v1/champion-icons/${id}.png`;
    }

    public getItemIcon(id: string | number): string {
        return `https://ddragon.leagueoflegends.com/cdn/${this._version}/img/item/${id}.png`;
    }

    public getSpellIcon(id: string | number): string {
        const full = this.spells[String(id)]?.image?.full;
        if (!full) return '';
        return `https://ddragon.leagueoflegends.com/cdn/${this._version}/img/spell/${full}`;
    }

    public getPerkIcon(id: string | number): string {
        const path = this.runeIcons[String(id)];
        if (path) {
            return `https://ddragon.leagueoflegends.com/cdn/img/${path}`;
        }
        const cPath = this.perks[String(id)]?.iconPath;
        if (!cPath) return '';
        return cPath.toLowerCase().replace('/lol-game-data/assets/', `${CDRAGON_BASE}/default/`);
    }

    public getProfileIcon(id: string | number): string {
        return `https://ddragon.leagueoflegends.com/cdn/${this._version}/img/profileicon/${id || 0}.png`;
    }

    public getAugmentIcon(id: string | number): string | undefined {
        const path = this.augments[String(id)]?.iconPath;
        if (!path) return undefined;
        return path.toLowerCase().replace('/lol-game-data/assets/', `${CDRAGON_BASE}/default/`);
    }

    public getAugmentTier(id: string | number): number {
        return this.augments[String(id)]?.tier || 0;
    }

    public getChampionList(): GameAssetOption[] {
        return this.championList;
    }

    public getItemList(): GameAssetOption[] {
        return this.itemList;
    }

    public getAugmentList(): GameAssetOption[] {
        return this.augmentList;
    }
}

export const gameDataService = new GameDataService();
