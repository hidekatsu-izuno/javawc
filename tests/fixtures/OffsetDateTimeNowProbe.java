import java.time.Clock;
import java.time.Instant;
import java.time.OffsetDateTime;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.util.TimeZone;

public final class OffsetDateTimeNowProbe {
    private static final class RecordedClock extends Clock {
        private final StringBuilder calls = new StringBuilder();

        public ZoneId getZone() {
            calls.append("zone");
            return ZoneOffset.ofHoursMinutes(5, 45);
        }
        public Instant instant() {
            calls.append("instant:");
            return Instant.ofEpochSecond(-3, 123_456_789);
        }
        public Clock withZone(ZoneId zone) {
            throw new UnsupportedOperationException();
        }
    }

    private static boolean between(Instant before, OffsetDateTime date, Instant after) {
        Instant instant = date.toInstant();
        return !instant.isBefore(before) && !instant.isAfter(after);
    }

    public static void main(String[] args) {
        ZoneId newYork = ZoneId.of("America/New_York");
        Instant summer = Instant.parse("2024-07-02T12:45:17.123456789Z");
        Instant winter = Instant.parse("2024-01-02T12:45:17.123456789Z");
        System.out.println("summer=" + OffsetDateTime.now(Clock.fixed(summer, newYork)));
        System.out.println("winter=" + OffsetDateTime.now(Clock.fixed(winter, newYork)));
        RecordedClock clock = new RecordedClock();
        System.out.println("custom=" + OffsetDateTime.now(clock) + ":" + clock.calls);

        Instant before = Instant.now();
        OffsetDateTime utc = OffsetDateTime.now(ZoneOffset.UTC);
        Instant after = Instant.now();
        System.out.println("utc=" + utc.getOffset() + ":" + between(before, utc, after));

        TimeZone original = TimeZone.getDefault();
        try {
            TimeZone.setDefault(TimeZone.getTimeZone("GMT+05:45"));
            before = Instant.now();
            OffsetDateTime current = OffsetDateTime.now();
            after = Instant.now();
            System.out.println("default=" + current.getOffset() + ":" + between(before, current, after));
        } finally {
            TimeZone.setDefault(original);
        }
        try {
            OffsetDateTime.now((Clock) null);
        } catch (NullPointerException error) {
            System.out.println("null-clock=" + error.getMessage());
        }
        try {
            OffsetDateTime.now((ZoneId) null);
        } catch (NullPointerException error) {
            System.out.println("null-zone=" + error.getMessage());
        }
    }
}
