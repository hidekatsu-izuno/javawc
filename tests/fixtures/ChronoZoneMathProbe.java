import java.time.*;
import java.time.chrono.*;
import java.time.temporal.*;

public class ChronoZoneMathProbe {
    static final class Calendar extends ChronoUntilProbe.Calendar {
        public ChronoLocalDate date(TemporalAccessor t) {
            return new ChronoZoneProbe.Date(LocalDate.from(t), this);
        }
    }

    static final class Measure extends ChronoArithmeticProbe.Shift {
        public long between(Temporal start, Temporal end) {
            ChronoZonedDateTime<?> a = (ChronoZonedDateTime<?>)start;
            ChronoZonedDateTime<?> b = (ChronoZonedDateTime<?>)end;
            System.out.println((a.getChronology() == b.getChronology()) + " " + b.getZone());
            return a.until(b, ChronoUnit.HOURS) / 3;
        }
    }

    static void failure(Runnable action) {
        try { action.run(); throw new AssertionError(); }
        catch (RuntimeException e) { System.out.println(e.getClass().getName()); }
    }

    static void exercise(ChronoZonedDateTime<?> start) {
        System.out.println(start);
        ChronoZonedDateTime<?> next = start.plus(1, ChronoUnit.DAYS);
        System.out.println(next);
        System.out.println(start.plus(24, ChronoUnit.HOURS));
        System.out.println(next.minus(1, ChronoUnit.DAYS));
        System.out.println(start.plus(Duration.ofMinutes(90)));
        System.out.println(start.with(ChronoField.HOUR_OF_DAY, 2));
        System.out.println(start.with(ChronoField.DAY_OF_MONTH, 1));
        System.out.println(start.with(ChronoField.OFFSET_SECONDS, 3600));
        System.out.println(start.with(ChronoField.INSTANT_SECONDS, start.toEpochSecond() + 7200));
        System.out.println(start.plus(1, new ChronoArithmeticProbe.Shift()));
        System.out.println(start.with(new ChronoArithmeticProbe.ThreeHourBlock(), 3));
        Temporal t = start;
        System.out.println(t.plus(1, ChronoUnit.HOURS).with(ChronoField.MINUTE_OF_HOUR, 45));
        for (ChronoUnit unit : new ChronoUnit[]{ChronoUnit.DAYS, ChronoUnit.HOURS, ChronoUnit.NANOS}) {
            System.out.println(unit + " " + start.until(next, unit) + " " + next.until(start, unit));
        }
        System.out.println(start.until(next.toInstant().atOffset(ZoneOffset.UTC), new Measure()));
    }

    public static void main(String[] args) {
        Calendar calendar = new Calendar();
        ZoneId paris = ZoneId.of("Europe/Paris");
        for (String date : new String[]{"2024-03-30", "2024-10-26"}) {
            exercise(calendar.date(LocalDate.parse(date)).atTime(LocalTime.of(12,30,0,7)).atZone(paris));
        }
        ChronoZonedDateTime<?> overlap = calendar.date(LocalDate.of(2024,10,27))
            .atTime(LocalTime.of(2,30)).atZone(paris).withLaterOffsetAtOverlap();
        System.out.println(overlap.with(ChronoField.MINUTE_OF_HOUR, 15));
        System.out.println(overlap.with(ChronoField.OFFSET_SECONDS, 7200));
        System.out.println(overlap.minus(1, ChronoUnit.HOURS));
        ChronoZonedDateTime<?> gap = calendar.date(LocalDate.of(2024,3,31))
            .atTime(LocalTime.of(1,30)).atZone(paris);
        System.out.println(gap.with(ChronoField.HOUR_OF_DAY, 2));
        System.out.println(gap.plus(1, ChronoUnit.HOURS));
        System.out.println(gap.with(ChronoField.INSTANT_SECONDS, gap.toEpochSecond() + 7200));
        ChronoZonedDateTime<?> iso = new ChronoZoneProbe.Date(LocalDate.of(2024,3,31),
            IsoChronology.INSTANCE).atTime(LocalTime.NOON).atZone(paris);
        failure(() -> gap.with(t -> iso));
        failure(() -> gap.plus(1, new ChronoArithmeticProbe.WrongType()));
        failure(() -> gap.plus(1, ChronoUnit.FOREVER));
        failure(() -> gap.plus(1, null));
        failure(() -> gap.with(null, 0));
        failure(() -> gap.until(overlap, ChronoUnit.FOREVER));
        failure(() -> gap.with(ChronoField.OFFSET_SECONDS, 64801));
        failure(() -> gap.with(ChronoField.HOUR_OF_DAY, 24));
        failure(() -> gap.until(null, ChronoUnit.SECONDS));
        failure(() -> gap.until(overlap, null));
        failure(() -> gap.until(LocalTime.NOON, ChronoUnit.SECONDS));
    }
}
