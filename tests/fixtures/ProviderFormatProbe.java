import java.time.*;
import java.time.chrono.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.*;

public class ProviderFormatProbe extends ProviderParseProbe {
    static class Reduced extends ProviderFormatProbe {
        int base;
        public ChronoLocalDate date(TemporalAccessor t) {
            System.out.println("base " + t);
            return new Date(LocalDate.of(base, 1, 1));
        }
    }

    public ChronoLocalDate date(TemporalAccessor t) {
        System.out.println("convert " + LocalDate.from(t));
        return new Date(LocalDate.from(t));
    }

    static void print(DateTimeFormatter f, TemporalAccessor t) {
        try {
            System.out.println(f.format(t));
        } catch (DateTimeException e) {
            System.out.println(e);
        }
    }

    public static void main(String[] args) {
        ProviderFormatProbe c = new ProviderFormatProbe();
        DateTimeFormatter f = DateTimeFormatter.ofPattern("uuuu-MM-dd", Locale.US).withChronology(c);
        for (String s : new String[]{"2024-13-28", "2024-03-03", "2023-02-28"}) {
            TemporalAccessor parsed = f.parse(s);
            LocalDate iso = LocalDate.from(parsed);
            ChronoLocalDate direct = c.new Date(iso);
            for (TemporalAccessor t : new TemporalAccessor[]{parsed, direct, iso}) {
                print(f, t);
                print(f.withChronology(null), t);
                print(DateTimeFormatter.ISO_LOCAL_DATE, t);
                print(DateTimeFormatter.ISO_LOCAL_DATE.withChronology(c), t);
                print(DateTimeFormatter.ISO_ORDINAL_DATE.withChronology(c), t);
                print(DateTimeFormatter.BASIC_ISO_DATE.withChronology(c), t);
                print(DateTimeFormatter.ISO_WEEK_DATE.withChronology(c), t);
                print(DateTimeFormatter.ofPattern("yyyy/MM/d DDD EEE MMMM", Locale.US).withChronology(c), t);
                print(new DateTimeFormatterBuilder().appendValue(ChronoField.MONTH_OF_YEAR)
                        .appendLiteral(':').appendValue(ChronoField.DAY_OF_MONTH)
                        .appendLiteral(':').appendValue(ChronoField.EPOCH_DAY)
                        .toFormatter(Locale.US).withChronology(c), t);
            }
        }
        ChronoLocalDateTime<?> local = c.new Date(LocalDate.of(2024, 12, 3)).atTime(LocalTime.of(1, 37, 45, 123000000));
        ChronoZonedDateTime<?> zoned = local.atZone(ZoneId.of("Asia/Tokyo"));
        DateTimeFormatter full = DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm:ss.SSS[ XXX][ VV]", Locale.US);
        for (TemporalAccessor t : new TemporalAccessor[]{local, zoned}) {
            print(full, t);
            print(full.withChronology(c), t);
            print(full.withChronology(IsoChronology.INSTANCE), t);
            print(DateTimeFormatter.ISO_LOCAL_DATE_TIME.withChronology(c), t);
        }
        print(DateTimeFormatter.ISO_ZONED_DATE_TIME.withChronology(c), zoned);
        print(full.withZone(ZoneId.of("Europe/Paris")), zoned);
        DateTimeFormatter names = DateTimeFormatter.ofPattern("G y MMMM dd HH:mm[ XXX][ VV]", Locale.US);
        for (Chronology calendar : new Chronology[]{JapaneseChronology.INSTANCE, MinguoChronology.INSTANCE,
                ThaiBuddhistChronology.INSTANCE, HijrahChronology.INSTANCE}) {
            ChronoLocalDateTime<?> stamp = calendar.date(LocalDate.of(2024, 12, 3)).atTime(LocalTime.NOON);
            print(names, stamp);
            print(names, stamp.atZone(ZoneId.of("Asia/Tokyo")));
        }
        Reduced reduced = new Reduced();
        for (int base : new int[]{2543, 0, -43}) {
            reduced.base = base;
            for (String pattern : new String[]{"uu-MM-dd", "yy-MM-dd"}) {
                DateTimeFormatter shortYear = DateTimeFormatter.ofPattern(pattern, Locale.US).withChronology(reduced);
                for (String year : new String[]{"00", "42", "43", "44", "99"}) {
                    TemporalAccessor result = shortYear.parse(year + "-13-01");
                    System.out.println(LocalDate.from(result));
                    print(shortYear, result);
                }
            }
        }
        DateTimeFormatter clock = DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm:ssXXX").withChronology(c);
        TemporalAccessor stamp = clock.parse("2024-13-02 14:21:09+02:00");
        print(clock, stamp);
        print(DateTimeFormatter.ISO_OFFSET_DATE_TIME.withChronology(c), stamp);
        print(clock.withChronology(IsoChronology.INSTANCE), stamp);
        print(DateTimeFormatter.ofPattern("uuuu-MM[-dd]").withChronology(c),
                DateTimeFormatter.ofPattern("uuuu-MM").withChronology(c).parse("2024-13"));
    }
}
