import java.time.*;
import java.time.temporal.*;

public class DurationTruncateProbe {
    public static void main(String[] args) {
        for (Duration d : new Duration[]{Duration.ZERO, Duration.ofNanos(-1), Duration.ofMillis(999),
                Duration.ofSeconds(-86400, 1), Duration.ofSeconds(86401, 123456789),
                Duration.ofSeconds(Long.MIN_VALUE, 900000001), Duration.ofSeconds(Long.MAX_VALUE, 1)}) {
            for (ChronoUnit unit : ChronoUnit.values()) {
                try {
                    Duration result = d.truncatedTo(unit);
                    System.out.println(result.getSeconds() + "/" + result.getNano() + "/" +
                            (d == result) + "/" + (result == Duration.ZERO));
                } catch (RuntimeException e) { System.out.println(e); }
            }
        }
    }
}
