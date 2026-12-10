import java.time.Instant;
import java.time.LocalTime;
import java.time.ZoneId;
import java.time.ZoneOffset;

public class LocalTimeInstantProbe {
    public static void main(String[] args) {
        System.out.println(LocalTime.ofInstant(Instant.MIN, ZoneOffset.MAX));
        System.out.println(LocalTime.ofInstant(Instant.MAX, ZoneOffset.MIN));
        System.out.println(LocalTime.ofInstant(Instant.ofEpochSecond(-1, 999_999_999), ZoneOffset.UTC));
        System.out.println(LocalTime.ofInstant(Instant.parse("2024-03-31T01:00:00Z"), ZoneId.of("Europe/Berlin")));
    }
}
