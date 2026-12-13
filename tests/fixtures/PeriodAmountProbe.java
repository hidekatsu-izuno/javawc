import java.time.*;
import java.time.chrono.*;
import java.time.temporal.*;
import java.util.*;

public class PeriodAmountProbe implements TemporalAmount {
    public List<TemporalUnit> getUnits() {
        return Arrays.asList(ChronoUnit.DAYS, ChronoUnit.YEARS);
    }
    public long get(TemporalUnit unit) { return unit == ChronoUnit.DAYS ? 3 : -2; }
    public Temporal addTo(Temporal t) { return t.plus(5, ChronoUnit.DAYS); }
    public Temporal subtractFrom(Temporal t) { return t.minus(5, ChronoUnit.DAYS); }

    static void failure(Runnable action) {
        try { action.run(); } catch (RuntimeException e) { System.out.println(e); }
    }
    public static void main(String[] args) {
        LocalDate leap = LocalDate.of(2020, 2, 29);
        Period p = Period.of(1, 1, 0);
        System.out.println(leap.plus(p));
        System.out.println(leap.minus(p));
        System.out.println(p.addTo(leap));
        System.out.println(p.subtractFrom(leap));
        System.out.println(LocalDate.of(2021, 1, 31).plus(Period.of(0, 1, 1)));
        System.out.println(leap.plus(Period.of(1, -12, 0)) == leap);
        System.out.println(leap.plus(Period.ofYears(1)));
        System.out.println(leap.until(leap.plus(p)));
        System.out.println(ChronoPeriod.between(leap, leap.minus(p)));
        System.out.println(LocalDateTime.of(2020, 2, 29, 12, 30).minus(p));
        System.out.println(LocalTime.of(12, 30).plus(Duration.ofMinutes(42)));
        ChronoPeriod cp = p;
        System.out.println(cp.getChronology() == IsoChronology.INSTANCE);
        System.out.println(Period.from(cp) == p);
        System.out.println(cp.plus(p).negated().normalized());
        System.out.println(cp.minus(p).multipliedBy(2));
        TemporalAmount custom = new PeriodAmountProbe();
        System.out.println(Period.from(custom));
        System.out.println(p.plus(custom));
        System.out.println(p.minus(custom));
        System.out.println(leap.plus(custom));
        failure(() -> Period.from(Duration.ZERO));
        failure(() -> Period.ofDays(Integer.MAX_VALUE).plus(Period.ofDays(1)));
        failure(() -> Period.ofDays(Integer.MIN_VALUE).minus(Period.ofDays(1)));
    }
}
