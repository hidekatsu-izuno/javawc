import java.time.*;
import java.time.chrono.*;
import java.time.temporal.*;

public class ChronoZoneProbe {
    static final class Date implements ChronoLocalDate {
        final LocalDate value;
        final Chronology calendar;
        Date(LocalDate value, Chronology calendar) {
            this.value = value;
            this.calendar = calendar;
        }
        public Chronology getChronology() { return calendar; }
        public int lengthOfMonth() { return value.lengthOfMonth(); }
        public long getLong(TemporalField field) { return value.getLong(field); }
        public Date plus(long amount, TemporalUnit unit) {
            return amount == 0 ? this : new Date(value.plus(amount, unit), calendar);
        }
        public Date with(TemporalField field, long amount) {
            return new Date(value.with(field, amount), calendar);
        }
        public ChronoPeriod until(ChronoLocalDate other) { throw new AssertionError(); }
        public long until(Temporal other, TemporalUnit unit) { return value.until(other, unit); }
        public String toString() { return "test-" + value; }
        public int hashCode() { return value.hashCode(); }
    }

    static void check(String date, int hour, int minute, ZoneId zone) {
        Chronology calendar = new ChronoUntilProbe.Calendar();
        ChronoLocalDateTime<?> local = new Date(LocalDate.parse(date), calendar)
            .atTime(LocalTime.of(hour, minute, 2, 123456789));
        ChronoZonedDateTime<?> first = local.atZone(zone);
        System.out.println(first + " " + first.toInstant() + " " + first.toEpochSecond());
        System.out.println((first.toLocalDateTime() == local) + " " + (first.getZone() == zone)
            + " " + (first.getChronology() == calendar) + " " + first.getOffset());
        System.out.println(first.isSupported(ChronoField.HOUR_OF_DAY)
            + " " + first.isSupported((TemporalField)null)
            + " " + first.getLong(ChronoField.INSTANT_SECONDS)
            + " " + first.get(ChronoField.OFFSET_SECONDS));
        ChronoZonedDateTime<?> last = first.withLaterOffsetAtOverlap();
        System.out.println(last + " " + last.toInstant());
        System.out.println((first == last) + " " + (last == last.withLaterOffsetAtOverlap())
            + " " + (first == first.withEarlierOffsetAtOverlap())
            + " " + first.equals(last.withEarlierOffsetAtOverlap()));
        System.out.println(last.withZoneSameLocal(zone) + " " + last.withZoneSameLocal(ZoneOffset.UTC));
        System.out.println(first.withZoneSameInstant(zone) == first);
        ChronoZonedDateTime<?> utc = last.withZoneSameInstant(ZoneOffset.UTC);
        System.out.println(utc.toInstant() + " " + utc.getZone() + " " + (utc.getChronology() == calendar));
        ChronoZonedDateTime<?> back = calendar.zonedDateTime(utc.toInstant(), zone);
        System.out.println(back.toInstant() + " " + back.getOffset() + " " + back.toLocalTime()
            + " " + (back.getChronology() == calendar));
        System.out.println(first.hashCode() == (first.toLocalDateTime().hashCode()
            ^ first.getOffset().hashCode() ^ Integer.rotateLeft(zone.hashCode(), 3)));
    }

    static final class WallTime implements TemporalAccessor {
        final LocalDateTime local = LocalDateTime.of(2024, 10, 27, 2, 14);
        public boolean isSupported(TemporalField f) { return local.isSupported(f); }
        public long getLong(TemporalField f) { return local.getLong(f); }
        @SuppressWarnings("unchecked")
        public <R> R query(TemporalQuery<R> query) {
            if (query == TemporalQueries.zone() || query == TemporalQueries.zoneId())
                return (R)ZoneId.of("Europe/Paris");
            return local.query(query);
        }
    }

    static void fromAccessor() {
        Chronology calendar = new ChronoUntilProbe.Calendar();
        for (TemporalAccessor t : new TemporalAccessor[] {
                OffsetDateTime.parse("2020-01-15T00:11:00-05:00"), new WallTime()}) {
            ChronoZonedDateTime<?> z = calendar.zonedDateTime(t);
            System.out.println(z.toInstant() + " " + z.toLocalTime() + " " + z.getZone()
                + " " + (z.getChronology() == calendar));
        }
        try { calendar.zonedDateTime(LocalTime.NOON); }
        catch (DateTimeException e) {
            System.out.println(e + " " + e.getCause().getClass().getName());
        }
    }

    public static void main(String[] args) {
        fromAccessor();
        check("2024-02-29", 23, 59, ZoneOffset.ofHoursMinutes(5, 30));
        check("2024-02-29", 12, 45, ZoneId.of("Asia/Tokyo"));
        check("2024-03-31", 2, 30, ZoneId.of("Europe/Paris"));
        check("2024-10-27", 2, 30, ZoneId.of("Europe/Paris"));
        check("2024-10-06", 2, 15, ZoneId.of("Australia/Lord_Howe"));
        check("2011-12-30", 12, 15, ZoneId.of("Pacific/Apia"));
        try { new Date(LocalDate.MIN, IsoChronology.INSTANCE).atTime(LocalTime.NOON).atZone(null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
    }
}
