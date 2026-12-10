import java.time.LocalDate;
import java.time.Period;
import java.time.chrono.ChronoPeriod;
import java.time.temporal.ChronoUnit;
import java.time.temporal.TemporalAmount;

public final class PeriodProbe {
    private static void overflow(Runnable action) {
        try {
            action.run();
            System.out.println("ok");
        } catch (RuntimeException error) {
            System.out.println(error.getClass().getSimpleName() + ":" + error.getMessage());
        }
    }

    public static void main(String[] ignored) throws Exception {
        Period amount = Period.of(-2, 15, 3);
        ChronoPeriod chrono = amount;
        TemporalAmount temporal = chrono;
        System.out.println(amount + ":" + chrono.isZero() + ":" + chrono.isNegative()
                + ":" + amount.getYears() + ":" + amount.getMonths() + ":" + amount.getDays()
                + ":" + amount.toTotalMonths() + ":" + amount.hashCode());
        System.out.println(amount.normalized() + ":" + amount.negated() + ":" + amount.multipliedBy(3));
        System.out.println(amount.withYears(3).withMonths(0).withDays(-5)
                + ":" + amount.plusYears(3).plusMonths(-15).minusDays(1)
                + ":" + amount.minusYears(-1).minusMonths(7).plusDays(8));
        System.out.println(amount.equals(Period.of(-2, 15, 3)) + ":" + amount.equals(null)
                + ":" + (amount.plusDays(0) == amount) + ":" + (amount.withMonths(15) == amount)
                + ":" + (Period.of(0, 0, 0) == Period.ZERO) + ":" + (amount.multipliedBy(0) == Period.ZERO));
        System.out.println(Period.ofYears(5) + ":" + Period.ofMonths(15) + ":" + Period.ofWeeks(-2)
                + ":" + Period.ofDays(0) + ":" + (Period.ofMonths(11).normalized().getMonths() == 11));
        System.out.println(temporal.getUnits() + ":" + temporal.get(ChronoUnit.YEARS)
                + ":" + temporal.get(ChronoUnit.MONTHS) + ":" + temporal.get(ChronoUnit.DAYS)
                + ":" + (temporal.getUnits() == Period.ZERO.getUnits()));
        overflow(() -> temporal.get(ChronoUnit.WEEKS));
        overflow(() -> temporal.get(null));
        overflow(() -> temporal.getUnits().clear());
        for (LocalDate[] range : new LocalDate[][] {
            {LocalDate.of(2000, 1, 31), LocalDate.of(2000, 3, 30)},
            {LocalDate.of(2000, 3, 30), LocalDate.of(2000, 1, 31)},
            {LocalDate.of(2024, 2, 29), LocalDate.of(2025, 2, 28)},
            {LocalDate.of(0, 2, 29), LocalDate.of(-400, 4, 11)},
            {LocalDate.MIN, LocalDate.MAX},
            {LocalDate.MAX, LocalDate.MIN},
            {LocalDate.MIN, LocalDate.MIN}
        }) {
            System.out.println(Period.between(range[0], range[1]));
        }
        overflow(() -> Period.ofWeeks(Integer.MAX_VALUE));
        overflow(() -> Period.ofYears(Integer.MAX_VALUE).plusYears(1));
        overflow(() -> Period.ofYears(Integer.MIN_VALUE).negated());
        overflow(() -> Period.of(1, 2, 3).minusYears(Long.MIN_VALUE));
        overflow(() -> Period.of(0, 2, 3).minusYears(Long.MIN_VALUE));
        System.out.println(Period.class.getMethod("getUnits").getGenericReturnType().getTypeName());
    }
}
