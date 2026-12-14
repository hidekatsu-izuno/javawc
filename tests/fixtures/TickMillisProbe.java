import java.time.Clock;
import java.time.ZoneOffset;

public class TickMillisProbe {
    public static void main(String[] args) {
        Clock clock = Clock.tickMillis(ZoneOffset.UTC);
        System.out.println(clock + " " + clock.instant().getNano() % 1000000);
    }
}
