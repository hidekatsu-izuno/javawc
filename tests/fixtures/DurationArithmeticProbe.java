import java.time.Duration;
import java.time.format.DateTimeParseException;

public class DurationArithmeticProbe {
    static void show(Duration d) {
        System.out.println(d + "/" + d.getSeconds() + "/" + d.getNano());
    }

    public static void main(String[] args) {
        for (String input : new String[]{"PT0S", "PT-0.25S", "PT1.S", "pt2,5s", "PT1H59M59.999999999S",
                "P-1DT+2H", "-P1DT-2H+3M-4.5S", "P7D", "PT-9223372036854775807S"}) {
            Duration d = Duration.parse(new StringBuilder(input));
            show(d);
            show(d.negated());
            show(d.abs());
            show(d.plus(Duration.ofMillis(750)));
            show(d.minus(Duration.ofMillis(750)));
            System.out.println(d.plus(Duration.ZERO) == d);
        }
        show(Duration.ofSeconds(Long.MIN_VALUE, 1).negated());
        try { Duration.ofSeconds(Long.MIN_VALUE).negated(); throw new AssertionError(); }
        catch (ArithmeticException error) { System.out.println(error.getMessage()); }
        try { Duration.ofSeconds(Long.MAX_VALUE, 999999999).plus(Duration.ofNanos(1)); throw new AssertionError(); }
        catch (ArithmeticException error) { System.out.println(error.getMessage()); }
        for (String input : new String[]{"P", "PT", "PT1S1H", "PT1.0000000000S", "P3M", "P1DT", "PT1M1M",
                "PT100000000000000000000S", "P999999999999999D"}) {
            try { Duration.parse(input); throw new AssertionError(input); }
            catch (DateTimeParseException error) {
                System.out.println(error.getParsedString() + "/" + error.getErrorIndex() + "/" + error.getMessage());
            }
        }
    }
}
