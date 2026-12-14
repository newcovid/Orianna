import { TauriLocalProvider } from './tauri-local';
import { HubHttpProvider } from './hub-http';
import type { DataProvider } from './types';

export * from './types';
export * from './hub-http';
export { TauriLocalProvider } from './tauri-local';

export function isTauriRuntime(): boolean {
    if (typeof window === 'undefined') return false;
    return '__TAURI_INTERNALS__' in window || '__TAURI__' in window;
}

const initialProvider: DataProvider = isTauriRuntime()
    ? new TauriLocalProvider()
    : new HubHttpProvider();

let activeProvider: DataProvider = initialProvider;

export function getDataProvider(): DataProvider {
    return activeProvider;
}

export function setDataProvider(provider: DataProvider): void {
    activeProvider = provider;
}

export function getHubProvider(): HubHttpProvider | null {
    return activeProvider instanceof HubHttpProvider ? activeProvider : null;
}

export const dataProvider: DataProvider = activeProvider;
