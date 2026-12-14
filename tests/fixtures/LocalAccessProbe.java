import java.time.*;
import java.time.chrono.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.Locale;

public class LocalAccessProbe {
    static final class Trace extends Clock {
        String calls = "";
        public Instant instant() {
            calls += "instant ";
            return Instant.parse("2024-03-31T01:00:00.123456789Z");
        }
        public ZoneId getZone() {
            calls += "zone ";
            return ZoneId.of("Europe/Paris");
        }
        public Clock withZone(ZoneId zone) { throw new AssertionError(); }
    }

    static void error(Runnable action) {
        try { action.run(); throw new AssertionError(); }
        catch (RuntimeException e) { System.out.println(e); }
    }

    public static void main(String[] args) {
        Trace trace = new Trace();
        LocalTime time = LocalTime.now(trace);
        LocalDateTime stamp = LocalDateTime.now(trace);
        System.out.println(time + "|" + stamp + "|" + trace.calls);
        LocalDate date = stamp.toLocalDate();
        System.out.println(date.getEra() + "|" + LocalDate.of(0, 1, 1).getEra());
        ChronoLocalDate chrono = date;
        ChronoLocalDateTime<?> combined = chrono.atTime(time);
        System.out.println(combined + "|" + combined.equals(stamp));
        DateTimeFormatter fmt = DateTimeFormatter.ofPattern("[uuuu-MM-dd]['T'HH:mm:ss.SSS]", Locale.US);
        System.out.println(date.format(fmt) + "|" + time.format(fmt) + "|" + stamp.format(fmt));
        System.out.println(chrono.format(fmt) + "|" + combined.format(fmt));
        System.out.println(chrono.query(TemporalQueries.precision()) + "|" + combined.query(TemporalQueries.precision()));
        System.out.println(date.query(TemporalQueries.localDate()) == date);
        System.out.println(time.query(TemporalQueries.localTime()) == time);
        System.out.println(stamp.query(TemporalQueries.localTime()) == stamp.toLocalTime());
        TemporalQuery<String> query = t -> t.getClass().getSimpleName() + "/" + t.query(TemporalQueries.chronology());
        System.out.println(date.query(query) + "|" + time.query(query) + "|" + stamp.query(query));
        for (Instant instant : new Instant[] {Instant.ofEpochSecond(-1, 987654321), Instant.EPOCH,
                Instant.parse("2011-12-30T10:00:00Z")}) {
            for (ZoneId zone : new ZoneId[] {ZoneOffset.UTC, ZoneOffset.of("-03:30"), ZoneId.of("Pacific/Apia")}) {
                Clock fixed = Clock.fixed(instant, zone);
                System.out.println(LocalTime.now(fixed) + "|" + LocalDateTime.now(fixed));
            }
        }
        System.out.println(LocalTime.now(Clock.fixed(Instant.MAX, ZoneOffset.MAX)));
        error(() -> LocalDateTime.now(Clock.fixed(Instant.MAX, ZoneOffset.MAX)));
        error(() -> LocalTime.now((Clock) null));
        error(() -> LocalDateTime.now((Clock) null));
        System.out.println(LocalTime.MIDNIGHT.format(DateTimeFormatter.ISO_LOCAL_TIME));
        LocalDateTime beforeEpoch = LocalDateTime.of(1969, 12, 31, 23, 59, 59, 1);
        System.out.println(beforeEpoch.format(DateTimeFormatter.ISO_LOCAL_DATE_TIME));
        System.out.println(beforeEpoch.format(DateTimeFormatter.ISO_LOCAL_TIME));
        System.out.println(beforeEpoch.format(DateTimeFormatter.ISO_LOCAL_DATE));
        error(() -> time.format(DateTimeFormatter.ISO_OFFSET_TIME));
        error(() -> stamp.format(DateTimeFormatter.ISO_OFFSET_DATE_TIME));
        error(() -> date.format(null));
        error(() -> time.format(null));
        error(() -> stamp.format(null));
        error(() -> chrono.atTime(null));
    }
}
