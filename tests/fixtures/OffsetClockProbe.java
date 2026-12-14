import java.time.Clock;
import java.time.Duration;
import java.time.Instant;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;

public class OffsetClockProbe {
    static final class TracingClock extends Clock {
        final ZoneId zone;
        TracingClock(ZoneId zone) { this.zone = zone; }
        public ZoneId getZone() { System.out.println("zone"); return zone; }
        public Clock withZone(ZoneId next) { System.out.println("withZone"); return new TracingClock(next); }
        public Instant instant() { System.out.println("instant"); return Instant.EPOCH; }
        public long millis() { System.out.println("millis"); return Long.MAX_VALUE; }
    }

    public static void main(String[] args) {
        ZoneId paris = ZoneId.of("Europe/Paris");
        Clock base = Clock.fixed(Instant.parse("2024-03-31T00:59:59.999999999Z"), paris);
        System.out.println(Clock.offset(base, Duration.ZERO) == base);
        Clock next = Clock.offset(base, Duration.ofNanos(1));
        System.out.println(next + " " + next.getZone() + " " + next.instant() + " " + next.millis());
        System.out.println(next.instant().toEpochMilli());
        System.out.println(ZonedDateTime.now(next));
        System.out.println(next.withZone(ZoneId.of("Europe/Paris")) == next);
        System.out.println(next.withZone(ZoneOffset.UTC));
        Clock same = Clock.offset(base, Duration.ofNanos(1));
        System.out.println(next.equals(same) + " " + next.equals(base) + " "
                + next.equals(Clock.offset(base, Duration.ofNanos(2))) + " "
                + (next.hashCode() == (base.hashCode() ^ Duration.ofNanos(1).hashCode())));
        Clock negative = Clock.offset(next, Duration.ofNanos(-1500001));
        System.out.println(negative.instant() + " " + negative.millis());
        Clock traced = Clock.offset(new TracingClock(paris), Duration.ofMillis(1));
        System.out.println(traced.withZone(ZoneOffset.UTC).getZone());
        System.out.println(traced.instant());
        try { System.out.println(traced.millis()); }
        catch (ArithmeticException expected) { System.out.println(expected.getMessage()); }
        try { System.out.println(Clock.offset(null, Duration.ZERO)); }
        catch (NullPointerException expected) { System.out.println(expected.getMessage()); }
        try { System.out.println(Clock.offset(base, null)); }
        catch (NullPointerException expected) { System.out.println(expected.getMessage()); }
    }
}
