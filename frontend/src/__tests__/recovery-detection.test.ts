import { describe, it, expect } from "vitest";
import { calculateCurrentStreak } from "@/lib/streak";
import { ALL_DAYS_SCHEDULE } from "@/lib/schedule";
import { quotaFor, shouldOfferFreeze } from "@/lib/streak-freeze";
import { monthKey } from "@/lib/timezone";
import { toDateKey } from "@/lib/date";

describe("recovery detection pure logic", () => {
  it("detects broken streak >= 3 ending before yesterday and checks freeze eligibility", () => {
    const today = new Date();
    const dates: string[] = [];
    for (let i = 6; i >= 2; i--) {
      const d = new Date(today);
      d.setDate(today.getDate() - i);
      dates.push(toDateKey(d));
    }

    const beforeYesterday = new Date(today);
    beforeYesterday.setDate(today.getDate() - 2);
    const broken = calculateCurrentStreak(
      dates,
      toDateKey(beforeYesterday),
      ALL_DAYS_SCHEDULE,
    );
    expect(broken).toBe(5);

    const qBefore = quotaFor("free", monthKey(today), 0);
    expect(
      shouldOfferFreeze({
        remaining: qBefore.remaining,
        streakBeforeGap: broken,
      }),
    ).toBe(true);

    // After applying freeze for yesterday, quota reaches 0 and streak is preserved
    const yesterday = new Date(today);
    yesterday.setDate(today.getDate() - 1);
    const restored = calculateCurrentStreak(
      [...dates, toDateKey(yesterday)],
      toDateKey(today),
      ALL_DAYS_SCHEDULE,
    );
    expect(restored).toBe(6);

    const qAfter = quotaFor("free", monthKey(today), 1);
    expect(qAfter.remaining).toBe(0);
    expect(
      shouldOfferFreeze({
        remaining: qAfter.remaining,
        streakBeforeGap: broken,
      }),
    ).toBe(false);
  });

  it("does not offer a freeze for short streaks (< 3)", () => {
    expect(shouldOfferFreeze({ remaining: 1, streakBeforeGap: 2 })).toBe(false);
  });
});
