import java.time.*;
import java.time.chrono.*;
import java.time.temporal.*;

public class ChronoPeriodProbe {
    static final class Calendar extends ChronoUntilProbe.Calendar {
        final boolean fixed;
        Calendar(boolean fixed) { this.fixed = fixed; }
        public String getId() { return fixed ? "Fixed" : "Variable"; }
        public String toString() { return "calendar-" + getId(); }
        public int hashCode() { return fixed ? 13 : 12; }
        public ValueRange range(ChronoField f) {
            if (f != ChronoField.MONTH_OF_YEAR) throw new AssertionError();
            return fixed ? ValueRange.of(0, 12) : ValueRange.of(1, 12, 13);
        }
    }

    static final class Trace implements ChronoLocalDate {
        final Chronology calendar;
        Trace(Chronology c) { calendar = c; }
        public Chronology getChronology() { return calendar; }
        public int lengthOfMonth() { return 30; }
        public long getLong(TemporalField f) { throw new AssertionError(); }
        public ChronoPeriod until(ChronoLocalDate other) { return calendar.period(1, 2, 3); }
        public long until(Temporal other, TemporalUnit u) { throw new AssertionError(); }
        public Trace plus(long n, TemporalUnit u) {
            System.out.print(n + " " + u + " ");
            return this;
        }
    }

    static void check(Chronology c) {
        Trace date = new Trace(c);
        ChronoPeriod zero = c.period(0, 0, 0);
        ChronoPeriod a = c.period(1, -16, 3);
        ChronoPeriod b = ChronoPeriod.between(date, date);
        System.out.println(a.getClass().getName() + " " + (a.getChronology() == c));
        System.out.println(a + " " + a.getUnits() + " " + a.isNegative() + " " + a.isZero());
        for (TemporalUnit u : a.getUnits()) System.out.println(u + " " + a.get(u));
        System.out.println(zero + " " + zero.isZero() + " " + (zero.multipliedBy(2) == zero));
        System.out.println(a.plus(b) + " " + a.minus(b) + " " + a.negated());
        System.out.println(a.multipliedBy(-3) + " " + a.normalized() + " " + a.hashCode());
        System.out.println(a.equals(c.period(1, -16, 3)) + " " + a.equals(Period.of(1,-16,3)));
        System.out.println((a.normalized() == a) + " " + (b.normalized() == b));
        System.out.println(date.plus(a) == date);
        System.out.println(date.minus(b) == date);
        System.out.println(c.period(1, -13, 0).addTo(date) == date);
        System.out.println(c.period(3, 0, 1).subtractFrom(date) == date);
    }

    static void failure(Runnable action) {
        try { action.run(); throw new AssertionError(); }
        catch (RuntimeException e) { System.out.println(e); }
    }

    public static void main(String[] args) {
        Calendar fixed = new Calendar(true);
        Calendar variable = new Calendar(false);
        check(fixed);
        check(variable);
        ChronoPeriod p = fixed.period(1, -1, 2);
        failure(() -> p.plus(Period.ZERO));
        failure(() -> p.minus(variable.period(0, 1, 0)));
        failure(() -> p.addTo(LocalDate.of(2024, 2, 29)));
        failure(() -> p.subtractFrom(new Trace(variable)));
        failure(() -> p.get(ChronoUnit.HOURS));
        failure(() -> p.plus(null));
        failure(() -> p.addTo(null));
        failure(() -> fixed.period(Integer.MAX_VALUE, 13, 0).normalized());
        failure(() -> fixed.period(Integer.MIN_VALUE, 0, 0).negated());
        failure(() -> fixed.period(0, 0, Integer.MAX_VALUE).plus(p));
    }
}
