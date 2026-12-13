import java.time.*;
import java.time.temporal.*;
import java.util.*;

public class DurationAmountProbe {
    static class Amount implements TemporalAmount {
        public List<TemporalUnit> getUnits() { return Arrays.asList(ChronoUnit.DAYS, ChronoUnit.MICROS); }
        public long get(TemporalUnit unit) { return unit == ChronoUnit.DAYS ? 2 : -123456; }
        public Temporal addTo(Temporal t) { throw new AssertionError(); }
        public Temporal subtractFrom(Temporal t) { throw new AssertionError(); }
    }

    public static void main(String[] args) {
        for (Duration d : new Duration[]{Duration.ZERO, Duration.ofNanos(-1), Duration.ofMillis(999),
                Duration.ofSeconds(2, 12), Duration.ofSeconds(-5, 999999999)}) {
            TemporalAmount amount = d;
            System.out.println(amount.getUnits() + "/" + (amount.getUnits() == Duration.ZERO.getUnits()));
            for (TemporalUnit unit : amount.getUnits()) System.out.println(amount.get(unit));
            try { System.out.println(amount.get(ChronoUnit.HOURS)); }
            catch (UnsupportedTemporalTypeException e) { System.out.println(e); }
            Duration copy = Duration.from(amount);
            System.out.println(d.equals(copy) + "/" + (d == copy) + "/" + d.hashCode() + "/" + copy.hashCode());
            System.out.println(d.equals(null) + "/" + d.equals("x") + "/" + d.equals(Duration.ZERO));
            Comparable<Duration> cmp = d;
            System.out.println(d.compareTo(copy) + "/" + cmp.compareTo(Duration.ZERO) + "/" + d.compareTo(Duration.ofNanos(-2)));
            System.out.println(amount.addTo(Instant.EPOCH));
            System.out.println(amount.subtractFrom(Instant.EPOCH));
        }
        System.out.println(Duration.from(new Amount()));
        try { System.out.println(Duration.from(Period.ofDays(3))); }
        catch (UnsupportedTemporalTypeException e) { System.out.println(e); }
        try { System.out.println(Duration.from(null)); }
        catch (NullPointerException e) { System.out.println(e); }
        try { Duration.ZERO.getUnits().clear(); throw new AssertionError(); }
        catch (UnsupportedOperationException e) { System.out.println(e.getClass().getName()); }
    }
}
