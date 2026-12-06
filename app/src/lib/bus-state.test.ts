import {describe, expect, it} from 'vitest';

import {busStateBadge} from './bus-state';

describe('busStateBadge', () => {
  it('maps each controller state to a tone', () => {
    expect(busStateBadge('error active').tone).toBe('ok');
    expect(busStateBadge('error passive').tone).toBe('warn');
    expect(busStateBadge('bus-off').tone).toBe('error');
    expect(busStateBadge('closed').tone).toBe('neutral');
  });

  it('stays neutral when the state is unknown', () => {
    expect(busStateBadge(null))
        .toEqual({tone: 'neutral', label: 'No bus state'});
  });
});
