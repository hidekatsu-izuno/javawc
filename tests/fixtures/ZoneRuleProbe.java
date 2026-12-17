import java.time.*;
import java.time.zone.*;
import java.time.zone.ZoneOffsetTransitionRule.TimeDefinition;

public class ZoneRuleProbe {
    static final ZoneOffset std = ZoneOffset.ofHoursMinutes(5, 30);
    static final ZoneOffset summer = ZoneOffset.ofHours(6);

    static ZoneOffsetTransitionRule rule(int dom, DayOfWeek dow, LocalTime time,
            boolean end, TimeDefinition def, boolean gap) {
        return ZoneOffsetTransitionRule.of(Month.FEBRUARY, dom, dow, time, end,
                def, std, gap ? std : summer, gap ? summer : std);
    }

    static void show(int dom, DayOfWeek dow, LocalTime time, boolean end, TimeDefinition def, boolean gap) {
        ZoneOffsetTransitionRule r = rule(dom, dow, time, end, def, gap);
        ZoneOffsetTransitionRule copy = ZoneOffsetTransitionRule.of(r.getMonth(),
                r.getDayOfMonthIndicator(), r.getDayOfWeek(), r.getLocalTime(),
                r.isMidnightEndOfDay(), r.getTimeDefinition(), r.getStandardOffset(),
                r.getOffsetBefore(), r.getOffsetAfter());
        System.out.println(r);
        System.out.println(r.hashCode() + ":" + r.equals(copy) + ":" + r.equals(null)
                + ":" + r.equals(rule(dom, dow, time, end, def, !gap)));
        for (int year : new int[]{1900, 2000, 2023, 2024}) {
            ZoneOffsetTransition t = r.createTransition(year);
            System.out.println(t + " " + t.getInstant() + " " + t.getDateTimeAfter());
        }
    }

    public static void main(String[] args) {
        for (TimeDefinition def : TimeDefinition.values()) {
            System.out.println(TimeDefinition.valueOf(def.name()).createDateTime(
                    LocalDateTime.of(2024, 12, 31, 23, 45), std, summer));
            show(-1, DayOfWeek.SUNDAY, LocalTime.MIDNIGHT, true, def, true);
            show(-4, DayOfWeek.FRIDAY, LocalTime.of(2, 30, 15), false, def, false);
            show(8, DayOfWeek.SUNDAY, LocalTime.of(2, 0), false, def, true);
            show(-1, null, LocalTime.NOON, false, def, false);
            show(28, null, LocalTime.MIDNIGHT, false, def, true);
        }
        for (int i : new int[]{-29, 0, 32, 1, 2, 3, 4}) {
            try {
                System.out.println(rule(i, null, i == 2 ? LocalTime.ofNanoOfDay(1) : LocalTime.NOON,
                        i == 1, i == 3 ? null : TimeDefinition.WALL, true));
            } catch (RuntimeException e) { System.out.println(e); }
        }
    }
}
