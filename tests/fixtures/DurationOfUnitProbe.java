import java.time.Duration;
import java.time.temporal.ChronoUnit;
import java.time.temporal.UnsupportedTemporalTypeException;

public class DurationOfUnitProbe {
    static void check(long amount, ChronoUnit unit) {
        try {
            Duration value = Duration.of(amount, unit);
            System.out.println(value.getSeconds());
            System.out.println(value.getNano());
            System.out.println(value == Duration.ZERO);
        } catch (UnsupportedTemporalTypeException | ArithmeticException e) {
            System.out.println(e.getClass().getSimpleName());
            System.out.println(e.getMessage());
        }
    }

    public static void main(String[] args) {
        for (ChronoUnit unit : ChronoUnit.values()) {
            check(-17, unit);
            check(0, unit);
        }
        check(Long.MAX_VALUE, ChronoUnit.MICROS);
        check(Long.MIN_VALUE, ChronoUnit.MILLIS);
        check(Long.MIN_VALUE, ChronoUnit.DAYS);
        check(Long.MAX_VALUE, ChronoUnit.HALF_DAYS);
        try { check(0, null); throw new AssertionError(); }
        catch (NullPointerException ex) { System.out.println(ex.getClass().getSimpleName()); }
    }
}
