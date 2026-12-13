import java.time.*;
import java.time.chrono.ChronoZonedDateTime;
import java.time.temporal.*;

public class ZonedAdjustProbe {
    static class MinutesEast implements TemporalField {
        public TemporalUnit getBaseUnit() { return ChronoUnit.MINUTES; }
        public TemporalUnit getRangeUnit() { return ChronoUnit.DAYS; }
        public ValueRange range() { return ValueRange.of(-1080,1080); }
        public boolean isDateBased() { return false; }
        public boolean isTimeBased() { return true; }
        public boolean isSupportedBy(TemporalAccessor t) { return t.isSupported(ChronoField.OFFSET_SECONDS); }
        public ValueRange rangeRefinedBy(TemporalAccessor t) { return range(); }
        public long getFrom(TemporalAccessor t) { return t.getLong(ChronoField.OFFSET_SECONDS) / 60; }
        @SuppressWarnings("unchecked")
        public <R extends Temporal> R adjustInto(R t, long minutes) {
            if (!isSupportedBy(t)) throw new AssertionError();
            return (R)t.with(ChronoField.OFFSET_SECONDS, 60 * minutes);
        }
    }
    static void inspect(Temporal t) {
        System.out.println(t);
        for (ChronoField f : ChronoField.values()) {
            System.out.println(f);
            try { System.out.println(t.with(f, 1)); }
            catch (DateTimeException e) { System.out.println(e); }
        }
        for (long seconds : new long[]{3600,7200,-7200,64801}) {
            try { System.out.println(t.with(ChronoField.OFFSET_SECONDS,seconds)); }
            catch (DateTimeException e) { System.out.println(e); }
        }
        System.out.println(t.with(new MinutesEast(), 60));
        System.out.println(t.with(ZoneOffset.ofHours(-4)));
        System.out.println(t.with(LocalTime.of(8,15)));
        System.out.println(t.with(x -> x.with(ChronoField.HOUR_OF_DAY, 5)));
        if (t instanceof OffsetTime) return;
        System.out.println(t.with(Instant.ofEpochSecond(-100,5)));
        System.out.println(t.with(TemporalAdjusters.lastDayOfMonth()));
        System.out.println(t.with(LocalDate.of(2024,3,31)));
    }
    public static void main(String[] args) {
        ZonedDateTime z = ZonedDateTime.of(2024,10,27,2,45,15,123456789,ZoneId.of("Europe/Paris"));
        OffsetDateTime d = z.toOffsetDateTime();
        OffsetTime t = d.toOffsetTime();
        inspect(z);
        inspect(d);
        inspect(t);
        ChronoZonedDateTime<?> chrono = z;
        System.out.println(chrono.with(ChronoField.OFFSET_SECONDS,3600));
        System.out.println(chrono.with(LocalTime.of(1,45)));
        System.out.println(z.withDayOfMonth(31).withMonth(2).withYear(2023).withDayOfYear(12));
        System.out.println(d.withDayOfMonth(31).withMonth(2).withYear(2023).withDayOfYear(12));
        System.out.println(t.withHour(23).withMinute(59).withSecond(58).withNano(999));
        System.out.println(d.with(d) == d);
        System.out.println(t.with(t) == t);
        System.out.println(d.adjustInto(z.plusYears(1)));
        System.out.println(t.adjustInto(d.plusHours(1)));
        System.out.println(ZoneOffset.UTC.adjustInto(d));
    }
}
