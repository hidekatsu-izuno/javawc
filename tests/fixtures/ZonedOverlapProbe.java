import java.time.*;
import java.time.chrono.ChronoZonedDateTime;
import java.time.temporal.*;

public class ZonedOverlapProbe {
    static class QuarterHour implements TemporalUnit {
        public Duration getDuration() { return Duration.ofMinutes(15); }
        public boolean isDurationEstimated() { return false; }
        public boolean isTimeBased() { return true; }
        public boolean isDateBased() { return false; }
        @SuppressWarnings("unchecked")
        public <R extends Temporal> R addTo(R value, long n) {
            if (!(value instanceof ZonedDateTime)) throw new AssertionError();
            return (R) value.plus(n * 15, ChronoUnit.MINUTES);
        }
        public long between(Temporal a, Temporal b) {
            if (!(b instanceof ZonedDateTime)) throw new AssertionError();
            return a.until(b, ChronoUnit.MINUTES) / 15;
        }
    }

    static void overlap(ZonedDateTime first) {
        ZonedDateTime second = first.withLaterOffsetAtOverlap();
        System.out.println(first);
        System.out.println(second);
        System.out.println(first.withEarlierOffsetAtOverlap() == first);
        System.out.println(second.withLaterOffsetAtOverlap() == second);
        System.out.println(second.withEarlierOffsetAtOverlap().equals(first));
        System.out.println(first.until(second, ChronoUnit.MINUTES));
        System.out.println(second.withZoneSameLocal(first.getZone()) == second);
        System.out.println(second.withZoneSameLocal(ZoneOffset.UTC));
        System.out.println(second.withZoneSameInstant(ZoneOffset.UTC));
        ZonedDateTime fixed = second.withFixedOffsetZone();
        System.out.println(fixed);
        System.out.println(fixed.withFixedOffsetZone() == fixed);
        System.out.println(fixed.withLaterOffsetAtOverlap() == fixed);
        ChronoZonedDateTime<?> chrono = first;
        System.out.println(chrono.withLaterOffsetAtOverlap().withZoneSameInstant(ZoneOffset.UTC));
        System.out.println(chrono.withZoneSameLocal(ZoneOffset.UTC));
        QuarterHour unit = new QuarterHour();
        System.out.println(first.plus(2,unit));
        System.out.println(second.minus(2,unit));
        System.out.println(first.until(second.toOffsetDateTime(),unit));
    }

    public static void main(String[] args) {
        ZoneId paris = ZoneId.of("Europe/Paris");
        overlap(ZonedDateTime.of(2024,10,27,2,30,15,123456789,paris));
        overlap(ZonedDateTime.of(2024,4,7,1,45,0,7,ZoneId.of("Australia/Lord_Howe")));
        overlap(ZonedDateTime.of(2024,1,1,12,30,0,0,paris));
        System.out.println(ZonedDateTime.of(2024,3,31,2,15,0,0,ZoneOffset.UTC).withZoneSameLocal(paris));
        System.out.println(ZonedDateTime.of(2024,10,27,2,15,0,0,ZoneOffset.ofHours(1)).withZoneSameLocal(paris));
    }
}
