import java.time.Duration;

public class DurationUnitsProbe {
    static void parts(Duration value) {
        System.out.println(value.toDays() + "/" + value.toHours() + "/" + value.toMinutes()
                + "/" + value.toSeconds() + "/" + value.toMillis() + "/" + value.toNanos());
        System.out.println(value.toDaysPart() + "/" + value.toHoursPart() + "/" + value.toMinutesPart()
                + "/" + value.toSecondsPart() + "/" + value.toMillisPart() + "/" + value.toNanosPart());
    }

    public static void main(String[] args) {
        parts(Duration.ofSeconds(93784, 123456789));
        parts(Duration.ofSeconds(-93784, 123456789));
        parts(Duration.ofNanos(Long.MIN_VALUE));
        parts(Duration.ofNanos(Long.MAX_VALUE));
        System.out.println(Duration.ofDays(2).getSeconds() + "/" + Duration.ofMinutes(-3).getSeconds()
                + "/" + Duration.ofHours(-4).getSeconds() + "/" + (Duration.ofMinutes(0) == Duration.ZERO));
        try {
            Duration.ofDays(Long.MIN_VALUE);
            throw new AssertionError();
        } catch (ArithmeticException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            Duration.ofSeconds(9223372036L, 854775808).toNanos();
            throw new AssertionError();
        } catch (ArithmeticException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
