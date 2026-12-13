import java.time.*;
import java.time.format.DateTimeFormatter;
import java.time.temporal.*;

public class ZonedFromProbe implements TemporalAccessor {
    static final ZoneId PARIS = ZoneId.of("Europe/Paris");
    final boolean instant;
    ZonedFromProbe(boolean instant) { this.instant = instant; }
    public boolean isSupported(TemporalField f) {
        return instant && (f == ChronoField.INSTANT_SECONDS || f == ChronoField.NANO_OF_SECOND);
    }
    public long getLong(TemporalField f) {
        if (f == ChronoField.INSTANT_SECONDS) return -1;
        if (f == ChronoField.NANO_OF_SECOND) return 123456789;
        throw new AssertionError(f);
    }
    @SuppressWarnings("unchecked")
    public <T> T query(TemporalQuery<T> q) {
        if (q == TemporalQueries.zone()) return (T) PARIS;
        if (q == TemporalQueries.localDate()) return (T) LocalDate.of(2024,3,31);
        if (q == TemporalQueries.localTime()) return (T) LocalTime.of(2,30);
        return TemporalAccessor.super.query(q);
    }
    static void resolve(LocalDateTime local, ZoneOffset offset, ZoneId zone) {
        try {
            ZonedDateTime strict = ZonedDateTime.ofStrict(local, offset, zone);
            System.out.println(strict + "/" + (strict.getOffset() == offset));
        } catch (DateTimeException e) { System.out.println(e); }
        System.out.println(ZonedDateTime.ofInstant(local, offset, zone));
    }
    public static void main(String[] args) {
        ZonedDateTime leap = ZonedDateTime.of(2024,2,29,11,22,33,123456789,PARIS);
        System.out.println(ZonedDateTime.from(leap) == leap);
        System.out.println(ZonedDateTime.from(leap.toOffsetDateTime()));
        System.out.println(ZonedDateTime.from(new ZonedFromProbe(true)));
        System.out.println(ZonedDateTime.from(new ZonedFromProbe(false)));
        System.out.println(ZonedDateTime.from(DateTimeFormatter.ISO_ZONED_DATE_TIME.parse(
                "2024-10-27T02:30:00+01:00[Europe/Paris]")));
        for (LocalDateTime local : new LocalDateTime[]{LocalDateTime.of(2024,3,31,2,30),
                LocalDateTime.of(2024,10,27,2,30), leap.toLocalDateTime()}) {
            System.out.println(ZonedDateTime.of(local.toLocalDate(), local.toLocalTime(), PARIS));
            for (int h : new int[]{1,2,3}) resolve(local,ZoneOffset.ofHours(h),PARIS);
        }
        resolve(leap.toLocalDateTime(), ZoneOffset.ofHours(1), ZoneOffset.UTC);
        try { ZonedDateTime.from(leap.toLocalDateTime()); }
        catch (DateTimeException e) { System.out.println(e); System.out.println(e.getCause()); }
    }
}
