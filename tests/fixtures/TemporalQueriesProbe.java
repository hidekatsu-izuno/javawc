import java.time.*;
import java.time.chrono.IsoChronology;
import java.time.format.DateTimeFormatter;
import java.time.temporal.*;

public class TemporalQueriesProbe implements TemporalAccessor {
    final boolean region;
    String calls = "";

    TemporalQueriesProbe(boolean region) { this.region = region; }
    public boolean isSupported(TemporalField field) { return false; }
    public long getLong(TemporalField field) { throw new AssertionError("unexpected field"); }

    @SuppressWarnings("unchecked")
    public <R> R query(TemporalQuery<R> q) {
        if (q == TemporalQueries.zoneId()) {
            calls += "Z";
            return region ? (R) ZoneId.of("Europe/Paris") : null;
        }
        if (q == TemporalQueries.offset()) {
            calls += "O";
            return (R) ZoneOffset.ofTotalSeconds(-3600);
        }
        if (q == TemporalQueries.precision()) return (R) ChronoUnit.MILLIS;
        if (q == TemporalQueries.chronology()) return (R) IsoChronology.INSTANCE;
        if (q == TemporalQueries.localDate()) return (R) LocalDate.of(2001, 2, 3);
        if (q == TemporalQueries.localTime()) return (R) LocalTime.of(4, 5);
        return TemporalAccessor.super.query(q);
    }

    static void inspect(TemporalAccessor t) {
        System.out.println(TemporalQueries.zoneId().queryFrom(t));
        System.out.println(TemporalQueries.zone().queryFrom(t));
        System.out.println(TemporalQueries.precision().queryFrom(t));
        System.out.println(TemporalQueries.chronology().queryFrom(t) == IsoChronology.INSTANCE);
    }

    public static void main(String[] args) throws Exception {
        for (boolean region : new boolean[]{true, false}) {
            TemporalQueriesProbe p = new TemporalQueriesProbe(region);
            inspect(p);
            System.out.println(ZoneId.from(p));
            System.out.println(ZoneOffset.from(p));
            System.out.println(OffsetTime.from(p));
            System.out.println(OffsetDateTime.from(p));
            System.out.println(p.calls);
        }
        TemporalAccessor invalid = new TemporalAccessor() {
            public boolean isSupported(TemporalField f) { return true; }
            public int get(TemporalField f) {
                if (f != ChronoField.OFFSET_SECONDS) throw new AssertionError();
                return 7200;
            }
            public long getLong(TemporalField f) {
                if (f == ChronoField.EPOCH_DAY) return Long.MAX_VALUE;
                if (f == ChronoField.NANO_OF_DAY) return -1;
                throw new AssertionError();
            }
        };
        System.out.println(TemporalQueries.offset().queryFrom(invalid));
        try { TemporalQueries.localDate().queryFrom(invalid); }
        catch (DateTimeException e) { System.out.println(e); }
        try { TemporalQueries.localTime().queryFrom(invalid); }
        catch (DateTimeException e) { System.out.println(e); }
        LocalDate date = LocalDate.of(2024,2,29);
        LocalTime time = LocalTime.of(12,34);
        System.out.println(date.query(TemporalQueries.localDate()) == date);
        System.out.println(time.query(TemporalQueries.localTime()) == time);
        inspect(date);
        inspect(time);
        inspect(Instant.EPOCH);
        inspect(DateTimeFormatter.ISO_LOCAL_DATE.parse("2024-02-29"));
        inspect(DateTimeFormatter.ISO_ZONED_DATE_TIME.parse("2024-02-29T00:00:00+01:00[Europe/Paris]"));
        for (String name : new String[]{"zone", "zoneId", "offset", "localDate", "localTime",
                "precision", "chronology"}) {
            System.out.println(TemporalQueries.class.getMethod(name).getGenericReturnType().getTypeName());
        }
        try { OffsetTime.from(date); }
        catch (DateTimeException e) { System.out.println(e); System.out.println(e.getCause()); }
        try { OffsetDateTime.from(time); }
        catch (DateTimeException e) { System.out.println(e); System.out.println(e.getCause()); }
        TemporalAccessor broken = new TemporalAccessor() {
            public boolean isSupported(TemporalField f) { return false; }
            public long getLong(TemporalField f) { throw new AssertionError(); }
            public <T> T query(TemporalQuery<T> q) { throw new IllegalStateException("broken"); }
        };
        try { OffsetDateTime.from(broken); }
        catch (IllegalStateException e) { System.out.println(e); }
        try { ZoneId.from(date); } catch (DateTimeException e) { System.out.println(e); }
        try { ZoneOffset.from(time); } catch (DateTimeException e) { System.out.println(e); }
    }
}
