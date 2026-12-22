import { describe, expect, it } from 'vitest';
import { entered, rollPosition, signed } from './format';

describe('signed', () => {
  it('always shows the direction', () => {
    expect(signed(12)).toBe('+12');
    expect(signed(-8.25)).toBe('−8.3');
  });
  it('gives no direction to nothing', () => {
    expect(signed(0.01)).toBe('0');
  });
});

describe('rollPosition', () => {
  const roll = (value: number, min: number | null, max: number | null) => ({ value, min, max });
  it('is the place inside the range', () => {
    expect(rollPosition({ values: [roll(25, 20, 30)] })).toBe(0.5);
  });
  it('handles negative ranges', () => {
    expect(rollPosition({ values: [roll(-10, -15, -10)] })).toBe(1);
  });
  it('is unknown without a range', () => {
    expect(rollPosition({ values: [roll(3, null, null)] })).toBeNull();
    expect(rollPosition({ values: [] })).toBeNull();
  });
});

describe('entered', () => {
  it('keeps zero apart from empty', () => {
    expect(entered(0)).toBe(0);
    expect(entered(undefined)).toBeNull();
    expect(entered(NaN)).toBeNull();
  });
});
