import java.time.Clock;
import java.time.Instant;
import java.time.InstantSource;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;

public final class InstantSourceClockProbe {
    public static void main(String[] args) {
        Instant time = Instant.parse("2024-11-03T06:30:00.123456789Z");
        ZoneId zone = ZoneId.of("America/New_York");
        InstantSource source = new InstantSource() {
            @Override
            public Instant instant() {
                return time;
            }

            @Override
            public long millis() {
                return 197;
            }
        };
        Clock adapted = source.withZone(zone);
        System.out.println((adapted instanceof InstantSource) + "|" + adapted.millis()
                + "|" + ZonedDateTime.now(adapted));
        System.out.println((adapted.withZone(zone) == adapted) + "|"
                + ZonedDateTime.now(adapted.withZone(ZoneOffset.UTC)));
        System.out.println(InstantSource.fixed(time).instant().equals(time)
                + "|" + InstantSource.fixed(time).millis());
        System.out.println(InstantSource.system()
                + "|" + InstantSource.system().withZone(zone).getZone());
    }
}
