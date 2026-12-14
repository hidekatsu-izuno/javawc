import java.time.Clock;
import java.time.Duration;
import java.time.Instant;
import java.time.InstantSource;
import java.time.ZoneOffset;

public class OffsetSourceProbe {
    public static void main(String[] args) {
        InstantSource source = Clock.fixed(Instant.ofEpochSecond(-1, 2), ZoneOffset.ofHours(9));
        InstantSource zero = InstantSource.offset(source, Duration.ZERO);
        System.out.println(zero + " " + (zero == source));
        InstantSource next = InstantSource.offset(source, Duration.ofNanos(-3));
        System.out.println(next + " " + next.instant() + " " + next.millis());
        System.out.println(next.withZone(ZoneOffset.ofHours(-3)));
        InstantSource custom = () -> Instant.EPOCH;
        System.out.println(InstantSource.offset(custom, Duration.ofSeconds(90)).instant());
        try { System.out.println(InstantSource.offset(null, Duration.ZERO)); }
        catch (NullPointerException expected) { System.out.println(expected.getMessage()); }
    }
}
