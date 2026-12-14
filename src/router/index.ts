// src/router/index.ts
import { createRouter, createWebHistory } from 'vue-router';
import MainLayout from '../layout/MainLayout.vue';
import { getHubProvider } from '../core/providers';

const router = createRouter({
    history: createWebHistory(import.meta.env.BASE_URL),
    routes: [
        {
            path: '/login',
            name: 'HubAuth',
            component: () => import('../views/HubAuth.vue'),
            meta: { title: '登录 Orianna Hub', public: true },
        },
        {
            path: '/s/:token',
            name: 'ShareView',
            component: () => import('../views/ShareView.vue'),
            meta: { title: 'Orianna 战绩分享', public: true },
        },
        {
            path: '/',
            component: MainLayout,
            children: [
                {
                    path: '',
                    name: 'Dashboard',
                    component: () => import('../views/Dashboard.vue'),
                    meta: { title: '数据总览' },
                },
                {
                    path: 'history',
                    name: 'MatchHistory',
                    component: () => import('../views/MatchHistory.vue'),
                    meta: { title: '生涯战绩' },
                },
                {
                    path: 'compare',
                    name: 'Compare',
                    component: () => import('../views/Compare.vue'),
                    meta: { title: '数据对比' },
                },
                {
                    path: 'plugins',
                    name: 'Plugins',
                    component: () => import('../views/Plugins.vue'),
                    meta: { title: '创意工坊' },
                },
                {
                    path: 'plugins/editor/:id?',
                    name: 'PluginEditor',
                    component: () => import('../views/PluginEditor.vue'),
                    meta: { title: '图表可视化引擎' },
                },
                {
                    path: 'settings',
                    name: 'Settings',
                    component: () => import('../views/Settings.vue'),
                    meta: { title: '系统设置' },
                },
            ],
        },
    ],
});

router.beforeEach(async (to) => {
    const hub = getHubProvider();
    if (!hub) return true; // Desktop local Tauri runtime never requires web login
    if (to.meta?.public) return true;

    try {
        const status = hub.lastAuthStatus ?? (await hub.refreshAuthStatus());
        if (!status.authenticated) {
            return { name: 'HubAuth', query: { redirect: to.fullPath } };
        }
    } catch {
        return { name: 'HubAuth', query: { redirect: to.fullPath } };
    }
    return true;
});

export default router;
