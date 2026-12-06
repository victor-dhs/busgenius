export type BusTone = 'ok'|'warn'|'error'|'neutral';

/**
 * Badge tone and label for a bus state sent by `session_status` ("error
 * active", "error passive", "bus-off", "closed" or null when unknown).
 */
export function busStateBadge(busState: string|
                              null): {tone: BusTone; label: string} {
  switch (busState) {
    case 'error active':
      return {tone: 'ok', label: 'Error active'};
    case 'error passive':
      return {tone: 'warn', label: 'Error passive'};
    case 'bus-off':
      return {tone: 'error', label: 'Bus-off'};
    case 'closed':
      return {tone: 'neutral', label: 'Closed'};
    default:
      return {tone: 'neutral', label: 'No bus state'};
  }
}
