import java.time.LocalDate;
import java.time.chrono.*;
import java.time.format.*;
import java.time.temporal.ChronoField;
import java.util.Locale;

public class ShiftedFormatProbe {
    static void render(Chronology c, int leap) {
        for (String tag : new String[]{"en-US", "zh-TW", "th-TH", "ja-JP", "fr-FR"}) {
            Locale locale = Locale.forLanguageTag(tag);
            DateTimeFormatter f = DateTimeFormatter.ofPattern("G GGGG GGGGG uuuu-MM-dd yyyy D EEEE", locale);
            DateTimeFormatter numeric = DateTimeFormatter.ofPattern("yyyy-MM-dd", locale);
            DateTimeFormatter builder = new DateTimeFormatterBuilder()
                .appendValue(ChronoField.YEAR).appendLiteral('/')
                .appendValue(ChronoField.YEAR_OF_ERA).appendLiteral('/')
                .appendValue(ChronoField.ERA).appendLiteral('/')
                .appendValue(ChronoField.PROLEPTIC_MONTH).toFormatter(locale);
            for (int y : new int[]{-1, 0, 1, leap}) {
                ChronoLocalDate d = c.dateYearDay(y, 60);
                System.out.println(tag + " " + d + " " + f.format(d));
                System.out.println(f.withChronology(c).format(LocalDate.from(d)));
                System.out.println(f.withChronology(IsoChronology.INSTANCE).format(d));
                System.out.println(d.format(numeric) + " " + d.format(DateTimeFormatter.ISO_LOCAL_DATE));
                System.out.println(builder.format(d));
            }
        }
    }
    public static void main(String[] args) {
        for (String pattern : new String[]{"uuuu-D", "uuuu-DD", "uuuuDDD"}) {
            DateTimeFormatter f = DateTimeFormatter.ofPattern(pattern, Locale.ROOT);
            for (int day : new int[]{1, 60, 100, 366}) {
                try {
                    String text = f.format(LocalDate.ofYearDay(2024, day));
                    System.out.println(text + " " + LocalDate.parse(text, f));
                } catch (java.time.DateTimeException e) {
                    System.out.println(e.getMessage());
                }
            }
        }
        DateTimeFormatter f = DateTimeFormatter.ofPattern("uuuu-DDD", Locale.ROOT);
        System.out.println(LocalDate.parse("2023-366", f.withResolverStyle(ResolverStyle.LENIENT)));
        try {
            System.out.println(LocalDate.parse("2023-366", f));
        } catch (DateTimeParseException e) {
            System.out.println(e.getMessage());
        }
        render(MinguoChronology.INSTANCE, 113);
        render(ThaiBuddhistChronology.INSTANCE, 2567);
    }
}
