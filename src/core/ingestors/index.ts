import { LcuSgpIngestor } from './lcu-sgp';
import type { MatchIngestor } from './types';

export * from './types';
export { LcuSgpIngestor, resolveLocalSgpServerId } from './lcu-sgp';

let activeIngestor: MatchIngestor = new LcuSgpIngestor();

export function getMatchIngestor(): MatchIngestor {
    return activeIngestor;
}

export function setMatchIngestor(ingestor: MatchIngestor): void {
    activeIngestor = ingestor;
}

export const matchIngestor = activeIngestor;
