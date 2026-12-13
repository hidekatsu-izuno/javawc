import java.time.*;
import java.time.chrono.ChronoZonedDateTime;
import java.time.temporal.*;

public class ZonedArithmeticProbe {
    static final ZoneId PARIS = ZoneId.of("Europe/Paris");

    static void shift(Temporal start, Temporal end) {
        for (ChronoUnit u : ChronoUnit.values()) {
            System.out.println(u);
            try { System.out.println(start.plus(1, u)); }
            catch (DateTimeException e) { System.out.println(e); }
            try { System.out.println(start.minus(1, u)); }
            catch (DateTimeException e) { System.out.println(e); }
            try { System.out.println(start.until(end, u)); }
            catch (DateTimeException e) { System.out.println(e); }
        }
    }

    static void transition(ZonedDateTime start) {
        ZonedDateTime tomorrow = start.plusDays(1);
        System.out.println(tomorrow);
        System.out.println(start.plusHours(24));
        System.out.println(start.plus(Period.ofDays(1)));
        System.out.println(start.plus(Duration.ofDays(1)));
        System.out.println(tomorrow.minusDays(1));
        System.out.println(tomorrow.minusHours(24));
        System.out.println(ChronoUnit.HOURS.between(start,tomorrow));
        System.out.println(ChronoUnit.DAYS.between(start,tomorrow));
        ChronoZonedDateTime<?> chrono = start;
        System.out.println(chrono.plus(1, ChronoUnit.DAYS));
        System.out.println(chrono.minus(Period.ofMonths(1)));
        shift(start,tomorrow.withZoneSameInstant(ZoneOffset.UTC));
    }

    public static void main(String[] args) {
        transition(ZonedDateTime.of(2024,3,30,12,0,0,123456789,PARIS));
        transition(ZonedDateTime.of(2024,10,26,12,0,0,123456789,PARIS));
        ZonedDateTime fold = ZonedDateTime.of(2024,10,27,2,30,0,0,PARIS);
        System.out.println(fold.plusHours(1));
        System.out.println(fold.plusHours(1).minusHours(1));
        System.out.println(fold.plusHours(1).plusDays(0));
        ZonedDateTime winter = ZonedDateTime.of(2024,1,31,2,30,0,0,PARIS);
        System.out.println(winter.plus(Period.of(0,2,1)));
        System.out.println(winter.plusMonths(2).plusDays(1));
        System.out.println(winter.minusYears(1).plusWeeks(2).minusMinutes(35).plusSeconds(12).minusNanos(1));
        System.out.println(winter.minus(Long.MIN_VALUE,ChronoUnit.NANOS));
        OffsetDateTime od = winter.toOffsetDateTime();
        ZoneOffset other = ZoneOffset.ofHours(-7);
        System.out.println(od.withOffsetSameInstant(other));
        System.out.println(od.withOffsetSameLocal(other));
        System.out.println(od.plusMonths(1).minusWeeks(1).plusDays(2).minusSeconds(3));
        System.out.println(od.plus(Period.ofDays(1)).minus(Duration.ofHours(1)));
        shift(od, od.plusHours(49).withOffsetSameLocal(other));
        OffsetTime ot = od.toOffsetTime();
        System.out.println(ot.minusHours(4).plusMinutes(2).minusNanos(12345));
        System.out.println(ot.minus(Long.MIN_VALUE,ChronoUnit.SECONDS));
        shift(ot, OffsetTime.of(23,57,42,123456789,other));
    }
}
