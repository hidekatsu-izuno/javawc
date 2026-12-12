import java.time.Duration;
import java.time.temporal.ChronoUnit;
import java.util.concurrent.TimeUnit;

public class TimeUnitChronoProbe {
    public static void main(String[] args) {
        for (TimeUnit unit : TimeUnit.values()) {
            ChronoUnit chrono = unit.toChronoUnit();
            System.out.println(unit + " " + chrono + " " + (TimeUnit.of(chrono) == unit));
            System.out.println(Duration.of(2, chrono).toNanos());
        }
        for (ChronoUnit chrono : ChronoUnit.values()) {
            try {
                System.out.println(TimeUnit.of(chrono));
            } catch (IllegalArgumentException e) {
                System.out.println(e.getMessage());
            }
        }
        try {
            TimeUnit.of(null);
        } catch (NullPointerException e) {
            System.out.println(e.getMessage());
        }
    }
}
