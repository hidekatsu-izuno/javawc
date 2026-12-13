import java.time.*;
import java.time.temporal.*;

public class ZonedAccessProbe {
    // Confirm custom fields receive the original accessor, including its offset.
    static final class OffsetMinutes implements TemporalField {
        public TemporalUnit getBaseUnit() { return ChronoUnit.MINUTES; }
        public TemporalUnit getRangeUnit() { return ChronoUnit.DAYS; }
        public ValueRange range() { return ValueRange.of(-1080, 1080); }
        public boolean isDateBased() { return false; }
        public boolean isTimeBased() { return true; }
        public boolean isSupportedBy(TemporalAccessor t) { return t.isSupported(ChronoField.OFFSET_SECONDS); }
        public ValueRange rangeRefinedBy(TemporalAccessor t) {
            return ValueRange.of(-getFrom(t), getFrom(t));
        }
        public long getFrom(TemporalAccessor t) { return t.getLong(ChronoField.OFFSET_SECONDS) / 60; }
        public <R extends Temporal> R adjustInto(R t, long n) { throw new AssertionError(); }
    }

    static void inspect(TemporalAccessor t) {
        System.out.println(t);
        System.out.println(t.isSupported(null));
        for (ChronoField f : ChronoField.values()) {
            System.out.println(f + "/" + t.isSupported(f));
            try { System.out.println(t.range(f)); } catch (DateTimeException e) { System.out.println(e); }
            try { System.out.println(t.getLong(f)); } catch (DateTimeException e) { System.out.println(e); }
            try { System.out.println(t.get(f)); } catch (DateTimeException e) { System.out.println(e); }
        }
        TemporalField custom = new OffsetMinutes();
        System.out.println(t.isSupported(custom));
        System.out.println(t.range(custom));
        System.out.println(t.get(custom));
        System.out.println(t.getLong(custom));
        if (t instanceof Temporal) {
            Temporal value = (Temporal) t;
            System.out.println(value.isSupported((TemporalUnit)null));
            for (ChronoUnit u : ChronoUnit.values()) System.out.println(u + "/" + value.isSupported(u));
        }
    }
    public static void main(String[] args) {
        ZonedDateTime z = ZonedDateTime.of(2024,2,29,11,22,33,123456789,ZoneId.of("Europe/Paris"));
        inspect(z);
        inspect(z.toOffsetDateTime());
        inspect(OffsetTime.of(z.toLocalTime(), z.getOffset()));
        inspect(z.getOffset());
    }
}
