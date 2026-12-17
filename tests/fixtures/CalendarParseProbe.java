import java.time.*;
import java.time.chrono.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.Locale;

public class CalendarParseProbe {
    static void parse(DateTimeFormatter f, String text) {
        try {
            TemporalAccessor t = f.parse(text);
            System.out.print(text + " " + Chronology.from(t));
            for (ChronoField field : new ChronoField[] { ChronoField.YEAR, ChronoField.YEAR_OF_ERA,
                    ChronoField.ERA, ChronoField.MONTH_OF_YEAR, ChronoField.DAY_OF_MONTH,
                    ChronoField.DAY_OF_YEAR, ChronoField.EPOCH_DAY }) {
                if (t.isSupported(field)) System.out.print(" " + field + "=" + t.getLong(field));
            }
            if (t.isSupported(ChronoField.EPOCH_DAY)) {
                System.out.print(" " + f.format(t));
                System.out.print(" " + LocalDate.from(t) + " " + LocalDate.parse(text, f));
                System.out.print(" " + t.get(ChronoField.ERA) + " " + t.range(ChronoField.DAY_OF_MONTH));
            }
            System.out.println();
        } catch (DateTimeException ex) {
            System.out.println(text + " " + ex);
        }
    }
    public static void main(String[] args) {
        for (DateTimeFormatter f : new DateTimeFormatter[] {DateTimeFormatter.BASIC_ISO_DATE,
                DateTimeFormatter.ISO_ORDINAL_DATE, DateTimeFormatter.ISO_WEEK_DATE}) {
            for (String day : new String[] {"2019-12-30", "2020-12-31", "2021-01-03", "2021-01-04"}) {
                LocalDate d = LocalDate.parse(day);
                parse(f, f.format(d));
                parse(f, f.format(d.atTime(12, 0).atOffset(ZoneOffset.ofHoursMinutes(5, 30))));
            }
        }
        for (Chronology c : new Chronology[] { JapaneseChronology.INSTANCE, MinguoChronology.INSTANCE,
                ThaiBuddhistChronology.INSTANCE, HijrahChronology.INSTANCE, IsoChronology.INSTANCE }) {
            System.out.println(c);
            for (String tag : new String[] {"en-US", "ja-JP", "zh-TW", "th-TH", "ar-SA", "fr-FR"}) {
                for (String pattern : new String[] {"G y-MM-dd", "GGGG y MMMM dd", "GGGGG y DDD"}) {
                    DateTimeFormatter f = DateTimeFormatter.ofPattern(pattern, Locale.forLanguageTag(tag))
                            .withChronology(c).withResolverStyle(ResolverStyle.STRICT);
                    for (LocalDate d : new LocalDate[] {LocalDate.of(1911, 2, 28), LocalDate.of(2019, 4, 30),
                            LocalDate.of(2019, 5, 1), LocalDate.of(2024, 2, 29)}) {
                        parse(f, f.format(d));
                    }
                }
            }
            for (String pattern : new String[] {"uu-MM-dd", "G yy-MM-dd"}) {
                DateTimeFormatter f = DateTimeFormatter.ofPattern(pattern, Locale.US).withChronology(c);
                for (int year : new int[] {1999, 2000, 2024}) {
                    parse(f, f.format(LocalDate.of(year, 1, 1)));
                }
            }
            ChronoLocalDate date = c.dateEpochDay(19782);
            for (DateTimeFormatter f : new DateTimeFormatter[] {DateTimeFormatter.ISO_LOCAL_DATE, DateTimeFormatter.BASIC_ISO_DATE, DateTimeFormatter.ISO_ORDINAL_DATE,
                    DateTimeFormatter.ofPattern("uuuu-MM-dd"), DateTimeFormatter.ofPattern("uuuu-DDD")}) {
                f = f.withChronology(c);
                parse(f, f.format(date));
                System.out.println(f.format(LocalDate.from(date)));
            }
            for (ResolverStyle style : ResolverStyle.values()) {
                DateTimeFormatter f = DateTimeFormatter.ofPattern("u-M-d").withChronology(c).withResolverStyle(style);
                int y = date.get(ChronoField.YEAR);
                parse(f, y + "-2-30");
                parse(f, y + "-13-1");
                parse(f, y + "-1-0");
                parse(DateTimeFormatter.ofPattern("yyyy-MM").withChronology(c).withResolverStyle(style), "1445-01");
                DateTimeFormatter z = DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm XXX").withChronology(c)
                        .withResolverStyle(style);
                String text = z.format(OffsetDateTime.parse("2024-02-29T01:02:00+03:00"));
                System.out.println(ZonedDateTime.parse(text, z));
                System.out.println(LocalDateTime.from(z.parse(text)));
                System.out.println(z.format(z.parse(text)));
                System.out.println(DateTimeFormatter.ofPattern("uuuu-MM-dd").format(z.parse(text)));
            }
        }
    }
}
