import java.time.*;
import java.time.chrono.*;
import java.time.temporal.*;

public class ChronoZonedDefaultsProbe implements ChronoZonedDateTime<LocalDate> {
    private final ZonedDateTime value;
    private int instantCalls;
    private int chronologyCalls;

    public Chronology getChronology() {
        chronologyCalls++;
        return ChronoZonedDateTime.super.getChronology();
    }

    ChronoZonedDefaultsProbe(ZonedDateTime value) { this.value = value; }

    public ChronoLocalDateTime<LocalDate> toLocalDateTime() { return value.toLocalDateTime(); }
    public ZoneId getZone() { return value.getZone(); }
    public ZoneOffset getOffset() { return value.getOffset(); }
    public ZonedDateTime withEarlierOffsetAtOverlap() { return value.withEarlierOffsetAtOverlap(); }
    public ZonedDateTime withLaterOffsetAtOverlap() { return value.withLaterOffsetAtOverlap(); }
    public ZonedDateTime withZoneSameLocal(ZoneId zone) { return value.withZoneSameLocal(zone); }
    public ZonedDateTime withZoneSameInstant(ZoneId zone) { return value.withZoneSameInstant(zone); }
    public ZonedDateTime with(TemporalField field, long v) { return value.with(field, v); }
    public ZonedDateTime plus(long n, TemporalUnit unit) { return value.plus(n, unit); }
    public long until(Temporal t, TemporalUnit unit) { return value.until(t, unit); }
    public boolean isSupported(TemporalField field) { return value.isSupported(field); }
    public Instant toInstant() {
        instantCalls++;
        return ChronoZonedDateTime.super.toInstant();
    }

    public static void main(String[] args) {
        ZonedDateTime base = ZonedDateTime.of(1969, 10, 3, 12, 13, 14, 15, ZoneId.of("Europe/Paris"));
        ChronoZonedDefaultsProbe t = new ChronoZonedDefaultsProbe(base);
        System.out.println(t.query(TemporalQueries.zoneId()));
        System.out.println(t.query(TemporalQueries.zone()));
        System.out.println(t.query(TemporalQueries.offset()));
        System.out.println(t.query(TemporalQueries.chronology()));
        System.out.println(t.query(TemporalQueries.precision()));
        System.out.println(t.query(TemporalQueries.localDate()));
        System.out.println(t.query(TemporalQueries.localTime()));
        System.out.println(t.<String>query(v -> v == t ? "same" : "different"));
        System.out.println(t.toInstant());
        System.out.println(t.toEpochSecond());
        System.out.println(t.getLong(ChronoField.INSTANT_SECONDS));
        System.out.println(t.get(ChronoField.OFFSET_SECONDS));
        System.out.println(t.get(ChronoField.MONTH_OF_YEAR));
        System.out.println(t.range(ChronoField.DAY_OF_MONTH));
        System.out.println(t.isSupported(ChronoUnit.DAYS));
        System.out.println(t.isSupported(ChronoUnit.FOREVER));
        System.out.println(t.isEqual(base));
        System.out.println(t.isBefore(base.plusNanos(1)));
        System.out.println(t.isAfter(base.minusNanos(1)));
        System.out.println(t.compareTo(base));
        System.out.println(ChronoZonedDateTime.timeLineOrder().compare(t, base));
        System.out.println(t.instantCalls);
        System.out.println(ZonedDateTime.from(t));
        t.chronologyCalls = 0;
        try { System.out.println(t.minus(1, ChronoUnit.DAYS)); }
        catch (ClassCastException ex) { System.out.println(ex.getMessage()); }
        try { System.out.println(t.plus(Duration.ofMinutes(31))); }
        catch (ClassCastException ex) { System.out.println(ex.getMessage()); }
        try { System.out.println(t.minus(Duration.ofSeconds(1))); }
        catch (ClassCastException ex) { System.out.println(ex.getMessage()); }
        try { System.out.println(t.with(TemporalAdjusters.firstDayOfMonth())); }
        catch (ClassCastException ex) { System.out.println(ex.getMessage()); }
        try {
            t.with(v -> {
                System.out.println(t.chronologyCalls);
                return null;
            });
        } catch (NullPointerException ex) {
            System.out.println(ex.getClass().getName());
        }
        try {
            t.with(v -> { throw new IllegalArgumentException("callback"); });
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
    }
}
