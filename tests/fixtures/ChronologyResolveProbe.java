import java.time.chrono.*;
import java.time.LocalDate;
import java.time.format.ResolverStyle;
import java.time.temporal.*;
import java.util.*;

import static java.time.temporal.ChronoField.*;

public class ChronologyResolveProbe {
    static final class Custom extends AbstractChronology {
        public String getId() { return "Custom"; }
        public String getCalendarType() { return null; }
        public boolean isLeapYear(long year) { return IsoChronology.INSTANCE.isLeapYear(year); }
        public ChronoLocalDate date(int y, int m, int d) { return LocalDate.of(y, m, d); }
        public ChronoLocalDate dateYearDay(int y, int d) { return LocalDate.ofYearDay(y, d); }
        public ChronoLocalDate dateEpochDay(long day) { return LocalDate.ofEpochDay(day); }
        public ChronoLocalDate date(TemporalAccessor t) { return LocalDate.from(t); }
        public ValueRange range(ChronoField f) { return f.range(); }
        public int prolepticYear(Era era, int y) { return IsoChronology.INSTANCE.prolepticYear(era, y); }
        public Era eraOf(int n) { return IsoEra.of(n); }
        public List<Era> eras() { return Collections.emptyList(); }
    }
    static void check(Chronology c, ResolverStyle style, Object... pairs) {
        Map<TemporalField, Long> fields = new LinkedHashMap<>();
        for (int i = 0; i < pairs.length; i += 2) {
            fields.put((TemporalField) pairs[i], ((Number) pairs[i + 1]).longValue());
        }
        String prefix = c + " " + style + " " + fields;
        try {
            ChronoLocalDate date = c.resolveDate(fields, style);
            System.out.println(prefix + " -> " + date + " " + fields);
        } catch (RuntimeException ex) {
            System.out.println(prefix + " -> " + ex + " " + fields);
        }
    }
    static Map<TemporalField, Long> epoch() {
        Map<TemporalField, Long> fields = new HashMap<>();
        fields.put(EPOCH_DAY, 0L);
        return fields;
    }
    public static void main(String[] args) {
        ResolverStyle strict = ResolverStyle.STRICT;
        System.out.println(IsoChronology.INSTANCE.resolveDate(epoch(), strict));
        System.out.println(HijrahChronology.INSTANCE.resolveDate(epoch(), strict));
        System.out.println(MinguoChronology.INSTANCE.resolveDate(epoch(), strict));
        System.out.println(ThaiBuddhistChronology.INSTANCE.resolveDate(epoch(), strict));
        System.out.println(JapaneseChronology.INSTANCE.resolveDate(epoch(), strict));
        for (Chronology c : new Chronology[]{IsoChronology.INSTANCE, MinguoChronology.INSTANCE,
                ThaiBuddhistChronology.INSTANCE, JapaneseChronology.INSTANCE, HijrahChronology.INSTANCE, new Custom()}) {
            ChronoLocalDate date = c.dateEpochDay(19358);
            int year = date.get(YEAR);
            int era = date.get(ERA);
            int yoe = date.get(YEAR_OF_ERA);
            long pm = date.getLong(PROLEPTIC_MONTH);
            for (ResolverStyle style : ResolverStyle.values()) {
                check(c, style);
                check(c, style, EPOCH_DAY, -1, YEAR, 0, DAY_OF_YEAR, 17);
                check(c, style, YEAR, year, MONTH_OF_YEAR, 2, DAY_OF_MONTH, 29, HOUR_OF_DAY, 4);
                check(c, style, YEAR, year, MONTH_OF_YEAR, 14, DAY_OF_MONTH, 0);
                check(c, style, YEAR, year, MONTH_OF_YEAR, 1, DAY_OF_MONTH, -10);
                check(c, style, YEAR, year, DAY_OF_YEAR, 366);
                check(c, style, YEAR, year, DAY_OF_YEAR, 50);
                check(c, style, PROLEPTIC_MONTH, pm, DAY_OF_MONTH, 1);
                check(c, style, PROLEPTIC_MONTH, pm, MONTH_OF_YEAR, 10);
                check(c, style, YEAR_OF_ERA, yoe);
                check(c, style, ERA, era, YEAR_OF_ERA, yoe);
                check(c, style, ERA, era, YEAR_OF_ERA, yoe, MONTH_OF_YEAR, 2, DAY_OF_MONTH, 29);
                check(c, style, ERA, era, YEAR_OF_ERA, yoe, DAY_OF_YEAR, 34);
                check(c, style, YEAR_OF_ERA, yoe, DAY_OF_YEAR, 1);
                check(c, style, YEAR, year + 1, YEAR_OF_ERA, yoe, DAY_OF_YEAR, 4);
                check(c, style, ERA, 10);
                check(c, style, YEAR, year, MONTH_OF_YEAR, 2, ALIGNED_WEEK_OF_MONTH, 5,
                        ALIGNED_DAY_OF_WEEK_IN_MONTH, 3);
                check(c, style, YEAR, year, MONTH_OF_YEAR, 4, ALIGNED_WEEK_OF_MONTH, 1, DAY_OF_WEEK, 1);
                check(c, style, YEAR, year, ALIGNED_WEEK_OF_YEAR, 53, DAY_OF_WEEK, 7);
                check(c, style, YEAR, year, ALIGNED_WEEK_OF_YEAR, 6, ALIGNED_DAY_OF_WEEK_IN_YEAR, 3);
            }
        }
        for (ResolverStyle style : ResolverStyle.values()) {
            check(JapaneseChronology.INSTANCE, style, ERA, 3, YEAR_OF_ERA, 1, DAY_OF_YEAR, 1,
                    MONTH_OF_YEAR, 5, ALIGNED_WEEK_OF_MONTH, 1, DAY_OF_WEEK, 3, YEAR, 2019);
            check(JapaneseChronology.INSTANCE, style, ERA, 2, YEAR_OF_ERA, 33, MONTH_OF_YEAR, 4, DAY_OF_MONTH, 8);
            check(IsoChronology.INSTANCE, style, YEAR, -1, YEAR_OF_ERA, 2, DAY_OF_YEAR, 1);
            check(IsoChronology.INSTANCE, style, YEAR, 2025, ALIGNED_WEEK_OF_YEAR, 1, DAY_OF_WEEK, 15);
            check(IsoChronology.INSTANCE, style, YEAR, 2025, ALIGNED_WEEK_OF_YEAR, 1, DAY_OF_WEEK, -3);
            check(IsoChronology.INSTANCE, style, YEAR_OF_ERA, 1, ERA, -1, DAY_OF_YEAR, 1);
            check(IsoChronology.INSTANCE, style, YEAR_OF_ERA, Long.MAX_VALUE, ERA, 1);
            check(IsoChronology.INSTANCE, style, PROLEPTIC_MONTH, Long.MIN_VALUE, DAY_OF_MONTH, 31);
            check(IsoChronology.INSTANCE, style, ERA, 0, YEAR_OF_ERA, 3, DAY_OF_YEAR, 1);
            check(IsoChronology.INSTANCE, style, PROLEPTIC_MONTH, -1, DAY_OF_MONTH, 31);
            check(IsoChronology.INSTANCE, style, YEAR, 2019, MONTH_OF_YEAR, Long.MIN_VALUE, DAY_OF_MONTH, 1);
            check(JapaneseChronology.INSTANCE, style, ERA, 3, YEAR_OF_ERA, 1, MONTH_OF_YEAR, 4, DAY_OF_MONTH, 30);
            check(JapaneseChronology.INSTANCE, style, ERA, 2, YEAR_OF_ERA, 31, DAY_OF_YEAR, 121);
        }
    }
}
