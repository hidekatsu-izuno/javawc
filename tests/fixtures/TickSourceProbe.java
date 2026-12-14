import java.time.Clock;
import java.time.Duration;
import java.time.Instant;
import java.time.InstantSource;
import java.time.ZoneOffset;

public class TickSourceProbe {
    public static void main(String[] args) {
        InstantSource original = Clock.fixed(Instant.ofEpochSecond(12, 888888888), ZoneOffset.ofHours(7));
        InstantSource timed = InstantSource.tick(original, Duration.ofMillis(125));
        System.out.println(timed + " " + timed.instant() + " " + timed.millis());
        System.out.println(timed.withZone(ZoneOffset.ofHours(3)));
        InstantSource source = () -> Instant.ofEpochMilli(-4);
        System.out.println(InstantSource.tick(source, Duration.ofMillis(7)).instant());
        try { InstantSource.tick(null, Duration.ZERO); }
        catch (NullPointerException error) { System.out.println(error); }
    }
}
