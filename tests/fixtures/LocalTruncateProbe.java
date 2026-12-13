import java.time.*;
import java.time.temporal.*;

public class LocalTruncateProbe {
    static class Step implements TemporalUnit {
        final Duration d;
        Step(long seconds) { d = Duration.ofSeconds(seconds); }
        public Duration getDuration() { return d; }
        public boolean isDurationEstimated() { return false; }
        public boolean isDateBased() { return false; }
        public boolean isTimeBased() { return true; }
        public <R extends Temporal> R addTo(R t, long value) { throw new AssertionError(); }
        public long between(Temporal a, Temporal b) { throw new AssertionError(); }
    }
    static void show(ZonedDateTime z, TemporalUnit u) {
        try {
            System.out.println(z.toLocalTime().truncatedTo(u));
            System.out.println(z.toLocalDateTime().truncatedTo(u));
            System.out.println(z.toOffsetDateTime().truncatedTo(u));
            System.out.println(z.toOffsetDateTime().toOffsetTime().truncatedTo(u));
            System.out.println(z.truncatedTo(u));
        } catch (RuntimeException e) { System.out.println(e); }
    }
    public static void main(String[] args) {
        ZonedDateTime z = ZonedDateTime.of(2024,10,27,2,45,15,123456789,ZoneId.of("Europe/Paris"))
                .withLaterOffsetAtOverlap();
        for (ChronoUnit u : ChronoUnit.values()) show(z,u);
        for (long n : new long[]{0,7,900,86400,86401}) show(z,new Step(n));
        System.out.println(z.truncatedTo(ChronoUnit.HOURS));
        LocalTime time = z.toLocalTime();
        System.out.println(time.truncatedTo(ChronoUnit.NANOS) == time);
    }
}
