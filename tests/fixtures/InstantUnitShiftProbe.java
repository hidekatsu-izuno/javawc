import java.time.*;
import java.time.temporal.*;

public class InstantUnitShiftProbe {
    static class Tick implements TemporalUnit {
        public Duration getDuration() { return Duration.ofNanos(25); }
        public boolean isDurationEstimated() { return false; }
        public boolean isDateBased() { return false; }
        public boolean isTimeBased() { return true; }
        @SuppressWarnings("unchecked")
        public <R extends Temporal> R addTo(R value, long n) {
            return (R) value.plus(n * 25, ChronoUnit.NANOS);
        }
        public long between(Temporal a, Temporal b) { throw new AssertionError(); }
    }

    public static void main(String[] args) {
        Instant base = Instant.ofEpochSecond(-1, 987654321);
        Temporal temporal = base;
        for (long n : new long[]{0, -1, 1234567, Long.MIN_VALUE, Long.MAX_VALUE}) {
            for (ChronoUnit unit : ChronoUnit.values()) {
                try { System.out.println(base.plus(n, unit)); }
                catch (RuntimeException e) { System.out.println(e); }
                try { System.out.println(temporal.minus(n, unit)); }
                catch (RuntimeException e) { System.out.println(e); }
            }
        }
        Tick tick = new Tick();
        System.out.println(temporal.plus(2, tick));
        System.out.println(base.minus(3, tick));
        System.out.println(Duration.ofSeconds(1).plus(-3, tick));
        System.out.println(Duration.ofSeconds(-1, 42).minus(3, tick));
        Tick large = new Tick() {
            public Duration getDuration() { return Duration.ofSeconds(Long.MAX_VALUE); }
        };
        try { System.out.println(Duration.of(2, large)); }
        catch (ArithmeticException e) { System.out.println(e); }
    }
}
