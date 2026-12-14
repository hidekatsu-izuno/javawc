import java.time.*;
import java.time.temporal.*;

public class PartialArithmeticProbe {
    public static void main(String[] args) {
        Year y = Year.of(0);
        YearMonth m = y.atMonth(12);
        System.out.println(y.with(ChronoField.ERA, 1));
        System.out.println(y.with(ChronoField.YEAR_OF_ERA, 2));
        System.out.println(m.with(ChronoField.PROLEPTIC_MONTH, -1));
        System.out.println(m.with(Year.of(-2000)));
        System.out.println(y.with(Year.of(2000)));
        System.out.println(y.plus(Period.ofYears(1)));
        System.out.println(m.minus(Period.ofMonths(13)));
        System.out.println(y.plus(0, ChronoUnit.YEARS) == y);
        System.out.println(m.with(ChronoField.MONTH_OF_YEAR, 12) == m);
        for (Temporal value : new Temporal[] {y, m}) {
            for (ChronoUnit unit : ChronoUnit.values()) {
                if (value.isSupported(unit)) {
                    System.out.println(unit + "/" + value.plus(1, unit) + "/"
                        + value.until(LocalDate.of(2025, 1, 31), unit));
                }
            }
            try { value.plus(1, ChronoUnit.DAYS); throw new AssertionError(); }
            catch (DateTimeException e) { System.out.println(e); }
            try { value.with(ChronoField.DAY_OF_YEAR, 10); throw new AssertionError(); }
            catch (DateTimeException e) { System.out.println(e); }
            try { value.minus(Long.MAX_VALUE, ChronoUnit.CENTURIES); throw new AssertionError(); }
            catch (ArithmeticException e) { System.out.println(e); }
        }
    }
}
