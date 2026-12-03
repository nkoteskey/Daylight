import { useEffect, useState } from 'react';

/**
 * Calm timing (`DESIGN_CONTRACT_SOURCE_INTAKE.md`): nothing spins under a
 * second. `useSlow(active)` is true only once `active` has been true for
 * `delayMs`, so a fast operation shows nothing at all and a slow one shows a
 * still line of text — never a spinner.
 */
export function useSlow(active: boolean, delayMs = 1000): boolean {
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    if (!active) {
      setSlow(false);
      return;
    }
    const t = setTimeout(() => setSlow(true), delayMs);
    return () => clearTimeout(t);
  }, [active, delayMs]);
  return slow;
}
