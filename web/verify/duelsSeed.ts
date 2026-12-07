import type { LineageStanding, WorkDuels } from '../src/core/generated/types.generated';

const pausedWhy =
  "duels of engineering are paused: the owner overturned 4 of the judge's last 10 picks there, so it agrees with him on 60%, under the 70% duels need. They go on when the coach sets a lower share";
// Each lineage as the server stands it; the Duels tab reads its duel rating.
const rated = (template: string, work: string, rating: number, duels: number, won: number): LineageStanding => ({ template, work, score: 0, held: 0, corrected: 0, failed: 0, settled: false, duel: { template, work, rating, duels, won }, evidence: [] });
export const duelStandings: WorkDuels[] = [
  { work: 'engineering', standings: [rated('builder', 'engineering', 1688, 12, 9), rated('engineer', 'engineering', 1561, 1, 1), rated('reviewer', 'engineering', 1402, 11, 2)], judged: 10, overturned: 4, paused: pausedWhy },
  { work: 'research', standings: [rated('research', 'research', 1530, 3, 2), rated('analyst-with-a-very-long-template-name-that-has-nothing-to-break-on', 'research', 1470, 3, 1)], judged: 3, overturned: 0 },
  {
    work: 'customer-support-and-onboarding-for-the-enterprise-tier',
    standings: Array.from({ length: 14 }, (_, i) => rated(['support', 'writer', 'qc', 'engineer', 'builder', 'reviewer', 'research'][i % 7] + (i > 6 ? '-2' : ''), 'x', 1700 - i * 25, 2 + i, 1 + (i % 3))),
    judged: 9,
    overturned: 1,
  },
  { work: 'writing', standings: [], judged: 0, overturned: 0 },
];
