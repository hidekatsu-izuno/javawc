import java.time.Clock;
import java.time.Duration;
import java.time.Instant;
import java.time.ZoneId;
import java.time.ZoneOffset;

public class TickClockProbe {
    static final class SplitClock extends Clock {
        public ZoneId getZone() { return ZoneOffset.UTC; }
        public Clock withZone(ZoneId zone) { return Clock.fixed(instant(), zone); }
        public Instant instant() { return Instant.ofEpochSecond(1, 345678901); }
        public long millis() { return -7; }
    }

    static void show(Clock base, long step) {
        Duration tick = Duration.ofNanos(step);
        Clock clock = Clock.tick(base, tick);
        System.out.println(clock + " " + clock.instant());
        System.out.println(clock.equals(Clock.tick(base, tick)) + " " +
                clock.equals(base) + " " + (clock.hashCode() == (base.hashCode() ^ Long.hashCode(step))));
        try { System.out.println(clock.millis()); }
        catch (ArithmeticException error) {
            // JDK-8310232. Older JDKs divide by zero for submillisecond ticks.
            if (step >= 1_000_000 || !Boolean.getBoolean("unjw.reference")) throw error;
            System.out.println(base.millis());
        }
    }

    static void invalid(Clock base, Duration step) {
        try { System.out.println(Clock.tick(base, step)); }
        catch (RuntimeException error) { System.out.println(error); }
    }

    public static void main(String[] args) throws Exception {
        ZoneId paris = ZoneId.of("Europe/Paris");
        Clock base = Clock.fixed(Instant.ofEpochSecond(-1, 123456789), paris);
        System.out.println((Clock.tick(base, Duration.ZERO) == base) + " " +
                (Clock.tick(base, Duration.ofNanos(1)) == base));
        for (long step : new long[]{2, 1000, 2500000, 3000000, 7200000000000L}) {
            show(base, step);
        }
        Clock tick = Clock.tick(base, Duration.ofSeconds(1));
        System.out.println(tick.getZone() + " " + (tick.withZone(paris) == tick));
        System.out.println(tick.withZone(ZoneOffset.UTC));
        System.out.println(tick.equals(Clock.tick(base, Duration.ofSeconds(2))));
        System.out.println(Clock.tick(new SplitClock(), Duration.ofMillis(5)).instant());
        System.out.println(Clock.tick(new SplitClock(), Duration.ofNanos(500000)).instant());
        System.out.println(Clock.tickSeconds(ZoneOffset.UTC).instant().getNano());
        System.out.println(Clock.tickMinutes(paris).millis() % 60000);
        try {
            System.out.println(Clock.class.getMethod("tickMillis", ZoneId.class).getName());
        } catch (NoSuchMethodException missing) { System.out.println("no tickMillis"); }
        invalid(null, Duration.ZERO);
        invalid(base, null);
        invalid(base, Duration.ofNanos(-1));
        invalid(base, Duration.ofNanos(3));
        invalid(base, Duration.ofSeconds(Long.MAX_VALUE));
    }
}
