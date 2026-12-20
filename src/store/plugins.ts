// src/store/plugins.ts
import { defineStore } from 'pinia';
import { ref, computed } from 'vue';
import type { PluginConfig } from '../core/plugins/types';
import { dataProvider, type HubApiClient } from '../core/providers';
import { syncOrchestrator } from '../core/services/sync-orchestrator';

export type ExtendedPluginConfig = PluginConfig & { isCustom?: boolean };

export const usePluginStore = defineStore('plugins', () => {
    const allPlugins = ref<ExtendedPluginConfig[]>([]);
    const activePluginIds = ref<string[]>([]);

    const loadLocalPlugins = () => {
        try {
            const rawPlugins = import.meta.glob('../assets/plugins/*.json', { eager: true });
            const loaded = Object.values(rawPlugins).map(
                (mod: any) => mod.default || mod
            ) as ExtendedPluginConfig[];

            loaded.forEach((lp) => (lp.isCustom = false));

            const savedCustom = localStorage.getItem('orianna_custom_plugins');
            if (savedCustom) {
                const customParsed = JSON.parse(savedCustom) as ExtendedPluginConfig[];
                customParsed.forEach((cp) => {
                    cp.isCustom = true;
                    loaded.push(cp);
                });
            }

            const uniquePlugins = [...allPlugins.value];
            loaded.forEach((lp) => {
                const existingIndex = uniquePlugins.findIndex((p) => p.manifest.id === lp.manifest.id);
                if (existingIndex > -1) {
                    uniquePlugins[existingIndex] = lp;
                } else {
                    uniquePlugins.push(lp);
                }
            });
            allPlugins.value = uniquePlugins;

            const savedActive = localStorage.getItem('orianna_active_plugins');
            if (savedActive) {
                const parsed = JSON.parse(savedActive);
                activePluginIds.value =
                    parsed.length > 0 ? parsed : allPlugins.value.map((p) => p.manifest.id);
            } else {
                activePluginIds.value = allPlugins.value.map((p) => p.manifest.id);
            }
        } catch (error) {
            console.error('加载本地插件失败:', error);
        }
    };

    const importExternalPlugin = async (fileContent: string) => {
        try {
            const plugin: ExtendedPluginConfig = JSON.parse(fileContent);
            if (!plugin.manifest?.id || !plugin.dataQuery || !plugin.visualization) {
                throw new Error('JSON 格式不合法，缺少核心节点');
            }
            if (dataProvider.isReady) {
                const report = await dataProvider.validatePlugin(plugin);
                if (!report.valid) {
                    console.error('[Orianna Plugin Security] 插件未通过安全校验:', report.errors);
                    return false;
                }
            }
            return await saveEditedPlugin(plugin, true);
        } catch (err) {
            console.error('解析外部 JSON 失败', err);
            return false;
        }
    };

    const importMultiplePlugins = async (
        fileContents: string[]
    ): Promise<{ success: number; fail: number }> => {
        let success = 0;
        let fail = 0;
        for (const content of fileContents) {
            const ok = await importExternalPlugin(content);
            if (ok) success++;
            else fail++;
        }
        return { success, fail };
    };

    const exportPluginAsJson = (id: string): string | null => {
        const plugin = allPlugins.value.find((p) => p.manifest.id === id);
        if (!plugin) return null;
        const { isCustom: _, ...clean } = plugin;
        return JSON.stringify(clean, null, 4);
    };

    const saveEditedPlugin = async (plugin: ExtendedPluginConfig, autoEnable = false) => {
        plugin.isCustom = true;

        const existingIndex = allPlugins.value.findIndex((p) => p.manifest.id === plugin.manifest.id);
        if (existingIndex > -1) {
            allPlugins.value[existingIndex] = plugin;
        } else {
            allPlugins.value.push(plugin);
        }

        saveCustomPlugins();

        if (autoEnable && !activePluginIds.value.includes(plugin.manifest.id)) {
            activePluginIds.value.push(plugin.manifest.id);
            localStorage.setItem('orianna_active_plugins', JSON.stringify(activePluginIds.value));
            void syncOrchestrator.smartSync();
        }
        return true;
    };

    const togglePlugin = async (id: string) => {
        const index = activePluginIds.value.indexOf(id);
        if (index > -1) {
            activePluginIds.value.splice(index, 1);
        } else {
            activePluginIds.value.push(id);
            void syncOrchestrator.smartSync();
        }
        localStorage.setItem('orianna_active_plugins', JSON.stringify(activePluginIds.value));
    };

    const deleteCustomPlugin = (id: string) => {
        allPlugins.value = allPlugins.value.filter((p) => p.manifest.id !== id);
        const index = activePluginIds.value.indexOf(id);
        if (index > -1) {
            activePluginIds.value.splice(index, 1);
            localStorage.setItem('orianna_active_plugins', JSON.stringify(activePluginIds.value));
        }
        saveCustomPlugins();
    };

    const saveCustomPlugins = () => {
        const customPlugins = allPlugins.value.filter((p) => p.isCustom);
        localStorage.setItem('orianna_custom_plugins', JSON.stringify(customPlugins));
    };

    const activePlugins = computed(() => {
        return allPlugins.value.filter((p) => activePluginIds.value.includes(p.manifest.id));
    });

    // Expose active plugins to `syncOrchestrator` without creating a circular import with `store/user.ts`.
    syncOrchestrator.registerActivePluginsGetter(() => activePlugins.value);

    const syncFromCloud = async (client: HubApiClient): Promise<number> => {
        const cloudPlugins = await client.listCloudPlugins();
        let merged = 0;
        for (const item of cloudPlugins) {
            if (!item.config?.manifest?.id) continue;
            const cfg: ExtendedPluginConfig = { ...item.config, isCustom: true };
            const idx = allPlugins.value.findIndex((p) => p.manifest.id === cfg.manifest.id);
            if (idx > -1) {
                allPlugins.value[idx] = cfg;
            } else {
                allPlugins.value.push(cfg);
            }
            if (!activePluginIds.value.includes(cfg.manifest.id)) {
                activePluginIds.value.push(cfg.manifest.id);
            }
            merged++;
        }
        if (merged > 0) {
            saveCustomPlugins();
            localStorage.setItem('orianna_active_plugins', JSON.stringify(activePluginIds.value));
        }
        return merged;
    };

    const pushCustomPluginsToCloud = async (client: HubApiClient, isPublic = false): Promise<number> => {
        const customs = allPlugins.value.filter((p) => p.isCustom);
        let pushed = 0;
        for (const cp of customs) {
            const { isCustom: _, ...clean } = cp;
            await client.saveCloudPlugin(clean, isPublic);
            pushed++;
        }
        return pushed;
    };

    return {
        allPlugins,
        activePluginIds,
        activePlugins,
        loadLocalPlugins,
        importExternalPlugin,
        importMultiplePlugins,
        exportPluginAsJson,
        saveEditedPlugin,
        togglePlugin,
        deleteCustomPlugin,
        syncFromCloud,
        pushCustomPluginsToCloud,
    };
});
