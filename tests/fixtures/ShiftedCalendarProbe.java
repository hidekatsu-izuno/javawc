import java.time.*;
import java.time.chrono.*;
import java.time.temporal.*;

public class ShiftedCalendarProbe {
    static void probe(Chronology c, int leap) {
        System.out.println(c.getId() + "/" + c.getCalendarType() + " " + c.eras());
        ChronoLocalDate d = c.date(leap, 2, 29);
        System.out.println(d + " " + d.isLeapYear() + " " + d.lengthOfYear() + " " + d.lengthOfMonth());
        System.out.println(d.getChronology() == c);
        System.out.println(d.equals(c.dateYearDay(leap, 60)) + " " + d.hashCode());
        System.out.println(c.dateNow(Clock.fixed(Instant.EPOCH, ZoneOffset.UTC)));
        System.out.println(c.localDateTime(LocalDateTime.of(2024, 2, 29, 13, 45)));
        System.out.println(c.zonedDateTime(Instant.EPOCH, ZoneOffset.ofHours(-5)));
        System.out.println(c.zonedDateTime(Instant.EPOCH, ZoneId.of("Asia/Tokyo")).toInstant());
        System.out.println(c.dateEpochDay(d.toEpochDay()) + " " + LocalDate.from(d));
        for (int i = 0; i <= 1; i++) {
            Era era = c.eraOf(i);
            ChronoLocalDate a = c.date(era, 1, 1, 1);
            System.out.println(a + " " + a.getEra() + " " + c.dateYearDay(era, 1, 60));
            for (ChronoField f : ChronoField.values()) {
                if (a.isSupported(f)) {
                    System.out.println(f + " " + a.getLong(f) + " " + a.range(f) + " " + c.range(f));
                }
            }
            System.out.println(a.with(ChronoField.ERA, 1-i) + " " + a.plus(1-2*i, ChronoUnit.ERAS));
            System.out.println(d.until(a) + " " + a.until(d, ChronoUnit.MONTHS));
        }
        System.out.println(d.plus(1, ChronoUnit.YEARS) + " " + d.minus(1, ChronoUnit.MONTHS));
        System.out.println(d.with(ChronoField.YEAR, 1) + " " + d.atTime(LocalTime.NOON));
        System.out.println(c.date(LocalDate.MIN) + " " + c.date(LocalDate.MAX));
        try {
            System.out.println(c.date(leap + 1, 2, 29));
        } catch (DateTimeException e) {
            System.out.println(e);
        }
    }
    public static void main(String[] args) {
        MinguoDate m = MinguoDate.of(113, 2, 29);
        ThaiBuddhistDate t = ThaiBuddhistDate.of(2567, 2, 29);
        System.out.println(m + " " + t + " " + m.compareTo(t) + " " + m.isEqual(t));
        System.out.println(MinguoDate.from(t) + " " + ThaiBuddhistDate.from(m));
        System.out.println(m.plus(1, ChronoUnit.DAYS) + " " + t.with(ChronoField.YEAR, 2568));
        System.out.println(m.with(TemporalAdjusters.lastDayOfYear()) + " " + t.with(TemporalAdjusters.firstDayOfNextMonth()));
        System.out.println(m.plus(m.getChronology().period(1, 2, 3)) + " " + t.minus(t.getChronology().period(1, 2, 3)));
        System.out.println(m.get(ChronoField.YEAR) + " " + t.get(ChronoField.YEAR));
        System.out.println(m.getEra() + " " + t.getEra());
        probe(MinguoChronology.INSTANCE, 113);
        probe(ThaiBuddhistChronology.INSTANCE, 2567);
    }
}
