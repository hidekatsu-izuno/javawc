import java.time.Clock;
import java.time.Instant;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;

public final class ZonedClockProbe {
    private static final class TracingClock extends Clock {
        final StringBuilder calls = new StringBuilder();
        final Instant time;
        final ZoneId zone;

        TracingClock(Instant time, ZoneId zone) {
            this.time = time;
            this.zone = zone;
        }

        @Override
        public Instant instant() {
            calls.append('i');
            return time;
        }

        @Override
        public ZoneId getZone() {
            calls.append('z');
            return zone;
        }

        @Override
        public Clock withZone(ZoneId next) {
            return new TracingClock(time, next);
        }
    }

    private static void recent(Instant before, ZonedDateTime value, ZoneId zone) {
        Instant result = value.toInstant();
        boolean inRange = !result.isBefore(before) && !result.isAfter(Instant.now());
        System.out.println(inRange + "|" + value.getZone().equals(zone)
                + "|" + value.getOffset().equals(zone.getRules().getOffset(result)));
    }

    private static void expectNull(Runnable action) {
        try {
            action.run();
        } catch (NullPointerException expected) {
            System.out.println(expected.getMessage());
        }
    }

    public static void main(String[] args) {
        ZoneId defaultZone = ZoneId.systemDefault();
        System.out.println(defaultZone.getId());
        recent(Instant.now(), ZonedDateTime.now(), defaultZone);
        ZoneId kathmandu = ZoneId.of("Asia/Kathmandu");
        recent(Instant.now(), ZonedDateTime.now(kathmandu), kathmandu);
        recent(Instant.now(), ZonedDateTime.now(Clock.systemDefaultZone()), defaultZone);

        Instant time = Instant.parse("2024-03-31T01:30:12.123456789Z");
        ZoneId paris = ZoneId.of("Europe/Paris");
        Clock fixed = Clock.fixed(time, paris);
        ZonedDateTime zoned = ZonedDateTime.now(fixed);
        System.out.println(zoned + "|" + (zoned.getZone() == paris) + "|" + zoned.getNano());
        System.out.println(fixed + "|" + fixed.millis());
        System.out.println(fixed.equals(Clock.fixed(time, ZoneId.of("Europe/Paris")))
                + "|" + (fixed.withZone(paris) == fixed)
                + "|" + ZonedDateTime.now(fixed.withZone(ZoneOffset.UTC)));
        TracingClock tracing = new TracingClock(Instant.ofEpochSecond(-1, 400000000), kathmandu);
        System.out.println(ZonedDateTime.now(tracing) + "|" + tracing.calls);
        System.out.println(tracing.millis() + "|" + tracing.calls);
        Clock utc = Clock.systemUTC();
        System.out.println(utc + "|" + utc.equals(Clock.system(ZoneOffset.UTC)) + "|" + utc.hashCode());
        expectNull(() -> ZonedDateTime.now((ZoneId) null));
        expectNull(() -> ZonedDateTime.now((Clock) null));
        expectNull(() -> Clock.fixed(null, paris));
    }
}
