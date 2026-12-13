import java.time.Duration;
import java.time.format.DateTimeParseException;

public class DurationScaleProbe {
    static void show(Duration original, Duration value) {
        System.out.println(value.getSeconds() + "/" + value.getNano() + "/"
                + (original == value) + "/" + (value == Duration.ZERO));
    }

    public static void main(String[] args) {
        Duration[] durations = {Duration.ZERO, Duration.ofNanos(1), Duration.ofNanos(-5),
                Duration.ofSeconds(-3, 555555555), Duration.ofSeconds(7, 888888888),
                Duration.ofSeconds(Long.MIN_VALUE), Duration.ofSeconds(Long.MIN_VALUE, 1),
                Duration.ofSeconds(Long.MAX_VALUE, 999999999)};
        for (Duration d : durations) {
            for (long scale : new long[]{0, 1, -1, 2, -3, Long.MAX_VALUE, Long.MIN_VALUE}) {
                try { show(d, d.multipliedBy(scale)); }
                catch (ArithmeticException e) { System.out.println(e); }
                try { show(d, d.dividedBy(scale)); }
                catch (ArithmeticException e) { System.out.println(e); }
            }
        }
        for (String s : new String[]{"P", "P999999999999999D", "PT-9999999999999999H",
                "PT100000000000000000000S", "PT-9223372036854775809S",
                "PT+009223372036854775808M", "PT1H9223372036854775807S",
                "PT-9223372036854775808.1S", "-PT-9223372036854775808S",
                "-PT-9223372036854775808.1S", "PT99999999999999999999S1D"}) {
            try { throw new AssertionError(Duration.parse(s)); }
            catch (DateTimeParseException e) {
                System.out.println(e.getParsedString() + "/" + e.getErrorIndex());
                System.out.println(e);
                System.out.println(e.getCause());
            }
        }
    }
}
