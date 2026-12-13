import java.time.*;
import java.time.temporal.*;
import java.util.Locale;

public class TemporalDefaultsProbe implements Temporal {
    final long value;
    static int calls;
    TemporalDefaultsProbe(long value) { this.value = value; }
    public boolean isSupported(TemporalField f) { return f != ChronoField.YEAR; }
    public boolean isSupported(TemporalUnit u) { return u.isSupportedBy(this); }
    public long getLong(TemporalField f) { return value; }
    public Temporal with(TemporalField f, long n) { return new TemporalDefaultsProbe(n); }
    public Temporal plus(long n, TemporalUnit u) {
        calls++;
        if (u instanceof Step) {
            if (value == 0) throw new UnsupportedTemporalTypeException("unit");
            if (value == -1) throw new AssertionError("error");
            if (value == 1 || n == 1) throw new ArithmeticException("bound");
        }
        return new TemporalDefaultsProbe(value + n);
    }
    public long until(Temporal t, TemporalUnit u) { return ((TemporalDefaultsProbe)t).value - value; }
    public String toString() { return Long.toString(value); }

    static class Step implements TemporalUnit {
        public Duration getDuration() { return Duration.ofDays(1); }
        public boolean isDateBased() { return true; }
        public boolean isTimeBased() { return false; }
        public boolean isDurationEstimated() { return true; }
        public <R extends Temporal> R addTo(R t, long n) { return t; }
        public long between(Temporal a, Temporal b) { return 0; }
    }
    static class Digit implements TemporalField {
        public TemporalUnit getBaseUnit() { return ChronoUnit.DAYS; }
        public TemporalUnit getRangeUnit() { return ChronoUnit.MONTHS; }
        public ValueRange range() { return ValueRange.of(0, 9); }
        public boolean isDateBased() { return true; }
        public boolean isTimeBased() { return false; }
        public boolean isSupportedBy(TemporalAccessor t) { return true; }
        public ValueRange rangeRefinedBy(TemporalAccessor t) { return ValueRange.of(1, 8); }
        public long getFrom(TemporalAccessor t) { return t.getLong(this); }
        public <R extends Temporal> R adjustInto(R t, long n) { return t; }
        public String toString() { return "Digit"; }
    }

    public static void main(String[] args) throws Exception {
        Temporal t = new TemporalDefaultsProbe(9);
        System.out.println(t.with(a -> a.with(ChronoField.DAY_OF_MONTH, 4)));
        System.out.println(t.plus(Period.of(1, 2, 3)));
        System.out.println(t.minus(Period.of(1, 2, 3)));
        System.out.println(t.minus(7, ChronoUnit.DAYS));
        calls = 0;
        System.out.println(t.minus(Long.MIN_VALUE, ChronoUnit.DAYS));
        System.out.println(calls);
        System.out.println(t.query(TemporalQueries.precision()));
        System.out.println(t.query(TemporalQueries.chronology()));
        System.out.println(t.query(TemporalQueries.zoneId()));
        Digit d = new Digit();
        System.out.println(d.getDisplayName(Locale.ROOT));
        try { d.getDisplayName(null); } catch (NullPointerException e) { System.out.println(e); }
        for (TemporalField f : new TemporalField[]{ChronoField.DAY_OF_MONTH, ChronoField.YEAR,
                ChronoField.EPOCH_DAY, d}) {
            try {
                System.out.println(t.range(f));
                System.out.println(t.get(f));
            } catch (DateTimeException e) { System.out.println(e); }
        }
        Step unit = new Step();
        for (Temporal a : new Temporal[]{LocalTime.NOON, LocalDate.of(2020,2,29),
                LocalDateTime.of(2020,2,29,12,30), t, new TemporalDefaultsProbe(0),
                new TemporalDefaultsProbe(1), new TemporalDefaultsProbe(-1)}) {
            calls = 0;
            try { System.out.println(unit.isSupportedBy(a)); }
            catch (AssertionError e) { System.out.println(e); }
            System.out.println(calls);
        }
        System.out.println(Temporal.class.getMethod("minus", long.class, TemporalUnit.class).isDefault());
        System.out.println(Temporal.class.getMethod("plus", long.class, TemporalUnit.class).isDefault());
        System.out.println(TemporalUnit.class.getMethod("isSupportedBy", Temporal.class).isDefault());
    }
}
