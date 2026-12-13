import java.time.*;
import java.time.chrono.*;
import java.time.temporal.*;
import java.time.format.ResolverStyle;
import java.util.*;

public class ChronoUntilProbe {
    static final class Date implements ChronoLocalDate {
        final LocalDate date;
        final Chronology calendar;
        Date(LocalDate date) { this(date, IsoChronology.INSTANCE); }
        Date(LocalDate date, Chronology calendar) { this.date = date; this.calendar = calendar; }
        public Chronology getChronology() { return calendar; }
        public int lengthOfMonth() { return date.lengthOfMonth(); }
        public long getLong(TemporalField field) { return date.getLong(field); }
        public ChronoPeriod until(ChronoLocalDate end) { throw new AssertionError(); }
        public long until(Temporal end, TemporalUnit unit) {
            System.out.print("date(" + end + ") ");
            return date.until(end, unit);
        }
    }

    static class Calendar implements Chronology {
        public String getId() { return "test"; }
        public String getCalendarType() { return null; }
        public int compareTo(Chronology c) { return 7 * getId().compareTo(c.getId()); }
        public boolean isLeapYear(long year) { return IsoChronology.INSTANCE.isLeapYear(year); }
        public ChronoLocalDate date(int y, int m, int d) { throw new AssertionError(); }
        public ChronoLocalDate dateYearDay(int y, int d) { throw new AssertionError(); }
        public ChronoLocalDate dateEpochDay(long d) { throw new AssertionError(); }
        public ChronoLocalDate date(TemporalAccessor value) {
            System.out.println("calendar.date " + value.getClass().getName());
            return new Date(LocalDate.from(value), this);
        }
        public ValueRange range(ChronoField f) { return f.range(); }
        public int prolepticYear(Era era, int year) { throw new AssertionError(); }
        public Era eraOf(int n) { throw new AssertionError(); }
        public List<Era> eras() { return Collections.emptyList(); }
        public ChronoLocalDate resolveDate(Map<TemporalField, Long> fields, ResolverStyle style) {
            throw new AssertionError();
        }
    }

    static final class CustomUnit implements TemporalUnit {
        public Duration getDuration() { return Duration.ofSeconds(1); }
        public boolean isDurationEstimated() { return false; }
        public boolean isDateBased() { return false; }
        public boolean isTimeBased() { return true; }
        public <R extends Temporal> R addTo(R t, long amount) { throw new AssertionError(); }
        public long between(Temporal start, Temporal end) {
            System.out.print(start.getClass().getName() + " -> " + end.getClass().getName() + " ");
            return start.until(end, ChronoUnit.SECONDS);
        }
    }

    static void error(Runnable action) {
        try { action.run(); throw new AssertionError(); }
        catch (RuntimeException ex) { System.out.println(ex); }
    }

    public static void main(String[] args) {
        Date date = new Date(LocalDate.of(2024,2,29));
        ChronoLocalDateTime<?> start = date.atTime(LocalTime.of(23,59,59,999999999));
        System.out.println(ChronoLocalDate.from(date) == date);
        System.out.println(ChronoLocalDateTime.from(start) == start);
        System.out.println(ChronoLocalDate.from(start));
        for (LocalDateTime end : new LocalDateTime[] {LocalDateTime.of(2024,3,1,0,0),
                LocalDateTime.of(2024,2,29,12,0), LocalDateTime.of(2023,1,1,0,5),
                LocalDateTime.of(2024,3,31,23,59,59,999999999)}) {
            for (ChronoUnit unit : ChronoUnit.values()) {
                if (unit != ChronoUnit.FOREVER) System.out.println(unit + " " + start.until(end,unit));
            }
        }
        OffsetDateTime offset = OffsetDateTime.parse("2024-03-02T03:04:05-06:00");
        System.out.println(ChronoLocalDateTime.from(offset));
        System.out.println(start.until(offset, new CustomUnit()));
        System.out.println(start.until(start, ChronoUnit.NANOS));
        Chronology calendar = new Calendar();
        ChronoLocalDateTime<?> custom = new Date(date.date, calendar).atTime(LocalTime.NOON);
        System.out.println(ChronoLocalDate.from(custom).getChronology() == calendar);
        System.out.println(calendar.localDateTime(offset).getChronology() == calendar);
        System.out.println(custom.until(offset, ChronoUnit.MINUTES));
        System.out.println(custom.until(offset, new CustomUnit()));
        try { calendar.localDateTime(date.date); }
        catch (DateTimeException e) { System.out.println(e + " cause " + e.getCause()); }
        error(() -> start.until(null, null));
        error(() -> start.until(offset, null));
        error(() -> start.until(LocalDateTime.MAX, ChronoUnit.NANOS));
        error(() -> start.until(LocalDateTime.MIN, ChronoUnit.MICROS));
        error(() -> start.until(LocalDate.of(2024,1,1), ChronoUnit.DAYS));
        error(() -> ChronoLocalDate.from(LocalTime.NOON));
        error(() -> ChronoLocalDateTime.from(Instant.EPOCH));
        error(() -> ChronoLocalDateTime.from(null));
    }
}
