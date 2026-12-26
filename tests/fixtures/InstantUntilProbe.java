import java.time.*;
import java.time.temporal.*;

public class InstantUntilProbe {
    static final class Tick implements TemporalUnit {
        final Duration length;
        Tick(Duration length) { this.length = length; }
        public Duration getDuration() { return length; }
        public boolean isDurationEstimated() { return false; }
        public boolean isDateBased() { return false; }
        public boolean isTimeBased() { return true; }
        public boolean isSupportedBy(Temporal temporal) { return temporal instanceof Instant; }
        public <R extends Temporal> R addTo(R temporal, long n) { throw new AssertionError(); }
        public long between(Temporal a, Temporal b) {
            if (!(a instanceof Instant && b instanceof Instant)) throw new AssertionError();
            return a.until(b, ChronoUnit.NANOS) / length.toNanos();
        }
    }

    // JDK-8199095. Only correct a reference JVM's premature overflow.
    static void printFailure(RuntimeException error, Duration diff, ChronoUnit unit) {
        if (Boolean.getBoolean("unjw.reference") && error instanceof ArithmeticException
                && (unit == ChronoUnit.NANOS || unit == ChronoUnit.MICROS
                    || (unit == ChronoUnit.MILLIS
                        && System.getProperty("java.specification.version").compareTo("21") >= 0))) {
            long seconds = diff.getSeconds();
            int nanos = diff.getNano();
            if (seconds < 0 && nanos != 0) {
                seconds++;
                nanos -= 1000000000;
            }
            long divisor = unit.getDuration().getNano();
            try {
                System.out.println(Math.addExact(Math.multiplyExact(seconds, 1000000000L / divisor),
                        nanos / divisor));
                return;
            } catch (ArithmeticException outOfRange) {
                // Keep the original exception for a genuinely unrepresentable result.
            }
        }
        System.out.println(error);
    }

    static void compare(Instant a, Instant b) {
        Duration diff = Duration.between(a, b);
        System.out.println(diff.getSeconds() + "/" + diff.getNano());
        for (ChronoUnit unit : ChronoUnit.values()) {
            try { System.out.println(a.until(b, unit)); }
            catch (RuntimeException e) { printFailure(e, diff, unit); }
            try { System.out.println(unit.between(a, b)); }
            catch (RuntimeException e) { printFailure(e, diff, unit); }
        }
    }

    static void truncate(Instant t, TemporalUnit unit) {
        try {
            Instant value = t.truncatedTo(unit);
            System.out.println(value.getEpochSecond() + "/" + value.getNano() + "/" + (t == value));
        } catch (RuntimeException e) { System.out.println(e); }
    }

    public static void main(String[] args) {
        Instant edge = Instant.ofEpochSecond(0, 999999999);
        for (Instant t : new Instant[]{Instant.EPOCH, Instant.ofEpochSecond(1),
                Instant.ofEpochSecond(-86400, 1), Instant.ofEpochSecond(9223372037L),
                Instant.ofEpochSecond(9223372036855L), Instant.ofEpochSecond(9223372036854776L),
                Instant.MIN, Instant.MAX}) {
            compare(edge, t);
            compare(t, edge);
        }
        compare(Instant.MIN, Instant.MAX);
        compare(Instant.MAX, Instant.MIN);
        compare(Instant.MAX.minusNanos(1), Instant.MAX);
        for (ChronoUnit unit : ChronoUnit.values()) {
            System.out.println(edge.isSupported(unit) + "/" + unit.isSupportedBy(edge));
            truncate(Instant.ofEpochSecond(-1, 999999999), unit);
            truncate(Instant.ofEpochSecond(-86400, 1), unit);
            truncate(edge, unit);
        }
        Tick tick = new Tick(Duration.ofNanos(25));
        System.out.println(edge.isSupported(tick));
        System.out.println(edge.isSupported((TemporalUnit) null));
        System.out.println(edge.until(Instant.EPOCH, tick));
        System.out.println(edge.until(Instant.EPOCH.atOffset(ZoneOffset.UTC), tick));
        truncate(edge, tick);
        truncate(edge, new Tick(Duration.ofSeconds(7)));
        truncate(edge, new Tick(Duration.ZERO));
        truncate(edge, null);
        try { System.out.println(edge.until(null, ChronoUnit.DAYS)); }
        catch (RuntimeException e) { System.out.println(e); }
        try { System.out.println(edge.until(edge, null)); }
        catch (RuntimeException e) { System.out.println(e); }
    }
}
