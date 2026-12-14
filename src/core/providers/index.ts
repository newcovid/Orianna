import { TauriLocalProvider } from './tauri-local';
import type { DataProvider } from './types';

export * from './types';
export { TauriLocalProvider } from './tauri-local';

let activeProvider: DataProvider = new TauriLocalProvider();

export function getDataProvider(): DataProvider {
    return activeProvider;
}

export function setDataProvider(provider: DataProvider): void {
    activeProvider = provider;
}

export const dataProvider = activeProvider;
