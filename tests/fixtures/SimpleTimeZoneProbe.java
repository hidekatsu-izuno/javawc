import java.util.*;
import static java.util.Calendar.*;
import static java.util.SimpleTimeZone.*;

public class SimpleTimeZoneProbe {
    static final int HOUR_MS = 3600000;

    static long utc(int y, int m, int d, int h) {
        GregorianCalendar calendar = new GregorianCalendar(TimeZone.getTimeZone("UTC"), Locale.US);
        calendar.clear();
        calendar.set(y, m, d, h, 0, 0);
        return calendar.getTimeInMillis();
    }

    static void describe(SimpleTimeZone zone) {
        System.out.println(zone);
        System.out.println(zone.getRawOffset() + "/" + zone.useDaylightTime() + "/"
                + zone.observesDaylightTime() + "/" + zone.getDSTSavings() + "/" + zone.hashCode());
    }

    static void check(SimpleTimeZone zone, long instant) {
        for (long time = instant - 1; time <= instant + 1; time++) {
            System.out.println(time + "/" + zone.getOffset(time) + "/" + zone.inDaylightTime(new Date(time)));
        }
    }

    static void local(SimpleTimeZone zone, int month, int day, int hour) {
        Calendar c = new GregorianCalendar(zone, Locale.US);
        c.clear();
        c.set(2024, month, day, hour, 30);
        System.out.println(c.getTimeInMillis() + "/" + c.get(HOUR_OF_DAY)
                + "/" + c.get(ZONE_OFFSET) + "/" + c.get(DST_OFFSET));
    }

    static void invalid(Runnable action) {
        try {
            action.run();
            throw new AssertionError("accepted invalid time zone");
        } catch (RuntimeException expected) {
            System.out.println(expected.getClass().getName());
        }
    }

    public static void main(String[] args) throws Exception {
        SimpleTimeZone fixed = new SimpleTimeZone(345 * 60000, "Fixed");
        describe(fixed);
        System.out.println(fixed.getDisplayName(false, TimeZone.SHORT, Locale.US));
        SimpleTimeZone north = new SimpleTimeZone(-5 * HOUR_MS, "North",
                MARCH, 2, SUNDAY, 2 * HOUR_MS, NOVEMBER, 1, SUNDAY, 2 * HOUR_MS);
        north.setStartYear(2024);
        describe(north);
        check(north, utc(2023, JULY, 1, 0));
        check(north, utc(2024, MARCH, 10, 7));
        check(north, utc(2024, NOVEMBER, 3, 6));
        local(north, MARCH, 10, 2);
        local(north, NOVEMBER, 3, 1);
        System.out.println(north.getOffset(GregorianCalendar.AD, 2024, JULY, 1, MONDAY, 0));
        System.out.println(north.getOffset(GregorianCalendar.BC, 40, JULY, 1, FRIDAY, 0));

        SimpleTimeZone south = new SimpleTimeZone(10 * HOUR_MS, "South",
                OCTOBER, 1, SUNDAY, 2 * HOUR_MS, APRIL, -1, SUNDAY, 3 * HOUR_MS, HOUR_MS / 2);
        describe(south);
        check(south, utc(2024, JANUARY, 1, 0));
        check(south, utc(2024, APRIL, 27, 16) + HOUR_MS / 2);
        check(south, utc(2024, OCTOBER, 5, 16));

        SimpleTimeZone modes = new SimpleTimeZone(2 * HOUR_MS, "Modes",
                MARCH, 15, 0, 0, UTC_TIME, SEPTEMBER, 15, 0, HOUR_MS, STANDARD_TIME, HOUR_MS);
        describe(modes);
        check(modes, utc(2024, MARCH, 15, 0));
        check(modes, utc(2024, SEPTEMBER, 14, 23));
        SimpleTimeZone copy = (SimpleTimeZone) modes.clone();
        System.out.println(copy.equals(modes) + "/" + copy.hasSameRules(modes));
        copy.setID("Other");
        System.out.println(copy.equals(modes) + "/" + copy.hasSameRules(modes));
        copy.setRawOffset(0);
        copy.setStartRule(MARCH, 8, SUNDAY, 0, true);
        copy.setEndRule(SEPTEMBER, 30, SUNDAY, 0, false);
        copy.setDSTSavings(HOUR_MS / 2);
        describe(copy);
        check(copy, utc(2024, MARCH, 10, 0));
        check(copy, utc(2024, SEPTEMBER, 29, 0) - HOUR_MS / 2);
        System.out.println(copy.hasSameRules(modes) + "/" + modes.getRawOffset());
        copy.setStartRule(MARCH, 1, 24 * HOUR_MS);
        copy.setEndRule(JUNE, 1, 0);
        check(copy, utc(2024, MARCH, 2, 0));
        copy.setStartRule(MARCH, -1, SUNDAY, 0);
        copy.setEndRule(OCTOBER, -1, SUNDAY, 0);
        describe(copy);
        copy.setEndRule(0, 0, 0);
        System.out.println(copy.useDaylightTime() + "/" + copy.getDSTSavings());
        System.out.println(copy.hasSameRules(TimeZone.getTimeZone("UTC")));
        TimeZone initial = TimeZone.getDefault();
        try {
            TimeZone.setDefault(north);
            TimeZone saved = TimeZone.getDefault();
            System.out.println(saved.getClass().getName() + "/" + saved.equals(north));
        } finally {
            TimeZone.setDefault(initial);
        }
        invalid(() -> new SimpleTimeZone(0, null));
        invalid(() -> fixed.setStartRule(12, 1, 0));
        invalid(() -> fixed.setEndRule(FEBRUARY, 29, 0));
        invalid(() -> fixed.setStartRule(MARCH, 6, MONDAY, 0));
        invalid(() -> fixed.setEndRule(MARCH, 1, 8, 0));
        invalid(() -> fixed.setStartRule(MARCH, 1, -1));
        invalid(() -> fixed.setDSTSavings(0));
        invalid(() -> fixed.getOffset(9, 2020, 1, 1, MONDAY, 0));
        invalid(() -> fixed.getOffset(1, 2020, 1, 30, MONDAY, 0));
        invalid(() -> fixed.inDaylightTime(null));
        System.out.println(SimpleTimeZone.class.getField("UTC_TIME").getInt(null));
        System.out.println(SimpleTimeZone.class.getConstructors().length);
    }
}
