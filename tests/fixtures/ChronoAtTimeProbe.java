import java.time.*;
import java.time.chrono.*;
import java.time.temporal.*;

public class ChronoAtTimeProbe {
    static final class Date implements ChronoLocalDate {
        final LocalDate value;
        Date(int year) { value = LocalDate.of(year, 2, 1); }
        public Chronology getChronology() { return IsoChronology.INSTANCE; }
        public int lengthOfMonth() { return value.lengthOfMonth(); }
        public long getLong(TemporalField f) { return value.getLong(f); }
        public ValueRange range(TemporalField f) { return value.range(f); }
        public ChronoPeriod until(ChronoLocalDate d) { throw new AssertionError(); }
        public long until(Temporal t, TemporalUnit u) { throw new AssertionError(); }
        public int hashCode() { return value.hashCode(); }
        public String toString() { return "Custom:" + value; }
    }

    // A field that needs both components must receive the combined object.
    static final class DayHour implements TemporalField {
        public TemporalUnit getBaseUnit() { return ChronoUnit.HOURS; }
        public TemporalUnit getRangeUnit() { return ChronoUnit.MONTHS; }
        public ValueRange range() { return ValueRange.of(0, 743); }
        public ValueRange rangeRefinedBy(TemporalAccessor t) {
            return ValueRange.of(0, t.range(ChronoField.DAY_OF_MONTH).getMaximum() * 24 - 1);
        }
        public boolean isDateBased() { return false; }
        public boolean isTimeBased() { return false; }
        public boolean isSupportedBy(TemporalAccessor t) { return t instanceof ChronoLocalDateTime; }
        public long getFrom(TemporalAccessor t) {
            return (t.getLong(ChronoField.DAY_OF_MONTH) - 1) * 24 + t.getLong(ChronoField.HOUR_OF_DAY);
        }
        public <R extends Temporal> R adjustInto(R t, long n) { throw new AssertionError(); }
    }

    public static void main(String[] args) {
        LocalTime time = LocalTime.of(23, 9, 7, 123456789);
        for (int year : new int[]{1900, 2000, 2024}) {
            ChronoLocalDate date = new Date(year);
            ChronoLocalDateTime<?> stamp = date.atTime(time);
            System.out.println(date.isLeapYear() + "|" + date.lengthOfYear() + "|" + date.toEpochDay());
            System.out.println(stamp + "|" + stamp.getClass().getName());
            System.out.println((date == stamp.toLocalDate()) + "|" + (time == stamp.toLocalTime()));
            System.out.println(stamp.getChronology() == IsoChronology.INSTANCE);
            System.out.println(stamp.query(TemporalQueries.localDate()) + "|" + stamp.query(TemporalQueries.localTime()));
            System.out.println(stamp.get(ChronoField.DAY_OF_MONTH) + "|" + stamp.get(ChronoField.MINUTE_OF_HOUR));
            System.out.println(stamp.getLong(ChronoField.EPOCH_DAY) + "|" + stamp.getLong(ChronoField.NANO_OF_DAY));
            System.out.println(stamp.range(ChronoField.DAY_OF_MONTH) + "|" + stamp.range(ChronoField.SECOND_OF_MINUTE));
            System.out.println(stamp.isSupported(ChronoField.YEAR) + "|" + stamp.isSupported(ChronoField.HOUR_OF_DAY)
                + "|" + stamp.isSupported(ChronoField.INSTANT_SECONDS) + "|" + stamp.isSupported(ChronoUnit.FOREVER));
            System.out.println(date.isSupported(ChronoUnit.DAYS) + "|" + date.isSupported(ChronoUnit.HOURS));
            DayHour field = new DayHour();
            System.out.println(stamp.isSupported(field) + "|" + stamp.get(field) + "|" + stamp.getLong(field)
                + "|" + stamp.range(field));
            System.out.println(stamp.toInstant(ZoneOffset.ofHours(-5)) + "|" + stamp.toEpochSecond(ZoneOffset.UTC));
            System.out.println(stamp.adjustInto(LocalDateTime.of(2001, 1, 3, 0, 1)));
            System.out.println(date.adjustInto(LocalDate.of(2001, 1, 3)));
            System.out.println(stamp.equals(date.atTime(time)) + "|" + stamp.equals(date)
                + "|" + stamp.hashCode() + "|" + stamp.isAfter(date.atTime(LocalTime.NOON)));
        }
        try { new Date(2024).atTime(null); }
        catch (NullPointerException e) { System.out.println(e); }
    }
}
