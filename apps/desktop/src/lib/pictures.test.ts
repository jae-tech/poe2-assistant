import { expect, test, vi } from 'vitest';
import { remembering } from './pictures';

test('a picture is asked for once, a missing one again', async () => {
  const ask = vi.fn(async (raw: string) => (raw === 'ring' ? 'data:ring' : null));
  const picture = remembering(ask);
  expect(await Promise.all([picture('ring'), picture('ring')])).toEqual(['data:ring', 'data:ring']);
  expect(ask).toHaveBeenCalledTimes(1);
  expect(await picture('belt')).toBeNull();
  expect(await picture('belt')).toBeNull();
  expect(ask).toHaveBeenCalledTimes(3);
});

test('a failure is no picture', async () => {
  const picture = remembering(async () => {
    throw new Error('offline');
  });
  expect(await picture('ring')).toBeNull();
});
