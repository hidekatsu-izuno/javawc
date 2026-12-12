import java.time.DateTimeException;
import java.time.Duration;
import java.time.Instant;
import java.time.LocalTime;
import java.time.temporal.*;

public class DurationBetweenProbe {
    static void compare(Temporal a, Temporal b) {
        Duration diff = Duration.between(a, b);
        System.out.println(diff.getSeconds() + "/" + diff.getNano());
    }

    // A custom temporal makes the order of unit requests observable.
    static final class Clock implements Temporal {
        final long seconds, nanos;
        Clock(long seconds, long nanos) { this.seconds = seconds; this.nanos = nanos; }
        public boolean isSupported(TemporalUnit unit) { return unit == ChronoUnit.SECONDS; }
        public boolean isSupported(TemporalField field) { return field == ChronoField.NANO_OF_SECOND; }
        public long until(Temporal other, TemporalUnit unit) {
            if (unit == ChronoUnit.NANOS) {
                System.out.println("nanos");
                throw new ArithmeticException();
            }
            if (unit != ChronoUnit.SECONDS) throw new AssertionError();
            return ((Clock) other).seconds - seconds;
        }
        public long getLong(TemporalField field) {
            if (nanos < 0) throw new DateTimeException("no fraction");
            if (field != ChronoField.NANO_OF_SECOND) throw new AssertionError();
            return nanos;
        }
        public Temporal with(TemporalField f, long v) { throw new AssertionError(); }
        public Temporal plus(long n, TemporalUnit u) { throw new AssertionError(); }
    }
    public static void main(String[] args) {
        compare(Instant.MIN, Instant.MAX);
        compare(Instant.MAX, Instant.MIN);
        compare(Instant.ofEpochSecond(1, 900000000), Instant.ofEpochSecond(2, 1));
        compare(LocalTime.of(9, 10, 5, 2), LocalTime.of(9, 10, 5, 1));
        Clock a = new Clock(1, 800000000), b = new Clock(13, 100000000);
        compare(a, b);
        compare(b, a);
        compare(a, new Clock(15, -1));
    }
}
