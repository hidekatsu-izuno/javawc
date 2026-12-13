import java.time.Duration;

public class DurationPositiveProbe {
    public static void main(String[] args) {
        for (Duration d : new Duration[]{Duration.ZERO, Duration.ofNanos(1), Duration.ofNanos(-1),
                Duration.ofSeconds(Long.MAX_VALUE), Duration.ofSeconds(Long.MIN_VALUE)}) {
            System.out.println(d.isPositive() + "/" + d.isZero() + "/" + d.isNegative());
        }
    }
}
