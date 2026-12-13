import java.time.Duration;

public class DurationRatioProbe {
    public static void main(String[] args) {
        Duration[] values = {Duration.ZERO, Duration.ofNanos(3), Duration.ofNanos(-7),
                Duration.ofSeconds(1), Duration.ofSeconds(-1), Duration.ofSeconds(2, 123456789),
                Duration.ofSeconds(Long.MIN_VALUE), Duration.ofSeconds(Long.MAX_VALUE, 999999999)};
        for (Duration d : values) {
            for (Duration divisor : values) {
                try { System.out.println(d.dividedBy(divisor)); }
                catch (ArithmeticException e) { System.out.println(e); }
            }
        }
        try { System.out.println(Duration.ZERO.dividedBy(null)); }
        catch (NullPointerException e) { System.out.println(e); }
    }
}
