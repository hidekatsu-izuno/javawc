import java.time.*;
import java.time.temporal.*;

public class InstantFieldsProbe {
    static final class Fraction implements TemporalField {
        public TemporalUnit getBaseUnit() { return ChronoUnit.MILLIS; }
        public TemporalUnit getRangeUnit() { return ChronoUnit.SECONDS; }
        public ValueRange range() { return ValueRange.of(0, 999); }
        public boolean isDateBased() { return false; }
        public boolean isTimeBased() { return true; }
        public boolean isSupportedBy(TemporalAccessor t) { return t instanceof Instant; }
        public ValueRange rangeRefinedBy(TemporalAccessor t) { return range(); }
        public long getFrom(TemporalAccessor t) { return t.getLong(ChronoField.MILLI_OF_SECOND); }
        @SuppressWarnings("unchecked")
        public <R extends Temporal> R adjustInto(R t, long v) {
            return (R) t.with(ChronoField.MILLI_OF_SECOND, v);
        }
    }

    static void read(TemporalAccessor t, TemporalField f) {
        System.out.println(t.isSupported(f));
        try { System.out.println(t.range(f)); }
        catch (DateTimeException e) { System.out.println(e); }
        try { System.out.println(t.get(f)); }
        catch (DateTimeException e) { System.out.println(e); }
        try { System.out.println(t.getLong(f)); }
        catch (DateTimeException e) { System.out.println(e); }
    }

    static void replace(Instant t, TemporalField f, long value) {
        try {
            Instant changed = t.with(f, value);
            System.out.println(changed + "/" + (t == changed) + "/" + (changed == Instant.EPOCH));
        } catch (DateTimeException e) { System.out.println(e); }
    }

    public static void main(String[] args) {
        Instant t = Instant.ofEpochSecond(-9, 123456789);
        for (ChronoField field : ChronoField.values()) {
            read(t, field);
            replace(t, field, 1);
        }
        Temporal temporal = t;
        for (ChronoField field : new ChronoField[]{ChronoField.MILLI_OF_SECOND, ChronoField.MICRO_OF_SECOND,
                ChronoField.NANO_OF_SECOND, ChronoField.INSTANT_SECONDS}) {
            replace(t, field, field.getFrom(t));
            replace(t, field, -1);
            replace(t, field, Long.MAX_VALUE);
            System.out.println(temporal.with(field, 2));
        }
        Fraction fraction = new Fraction();
        read(t, fraction);
        replace(t, fraction, 678);
        System.out.println(t.isSupported((TemporalField) null));
        System.out.println(t.adjustInto(Instant.EPOCH));
        System.out.println(Instant.EPOCH.with(t));
        System.out.println(t.query(TemporalQueries.precision()));
        System.out.println(t.query(TemporalQueries.zoneId()));
        System.out.println(t.query(TemporalQueries.localTime()));
        System.out.println(t.query(TemporalQueries.offset()));
        System.out.println(t.query(Instant::from) == t);
        System.out.println(Instant.now(Clock.fixed(t, ZoneOffset.UTC)) == t);
        try { System.out.println(Instant.now(null)); }
        catch (NullPointerException e) { System.out.println(e); }
    }
}
