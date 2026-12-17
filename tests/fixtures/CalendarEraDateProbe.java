import java.time.LocalDate;
import java.time.chrono.*;
import java.time.format.*;
import java.time.temporal.ChronoField;
import java.util.Locale;

public class CalendarEraDateProbe {
    static void check(Chronology calendar, int... years) {
        for (String tag : new String[]{"en-US", "ja-JP", "zh-TW", "th-TH", "ar-SA", "fr-FR"}) {
            for (TextStyle style : TextStyle.values()) {
                DateTimeFormatter f = new DateTimeFormatterBuilder()
                    .appendText(ChronoField.ERA, style).appendPattern(" y-MM-dd")
                    .toFormatter(Locale.forLanguageTag(tag)).withChronology(calendar)
                    .withResolverStyle(ResolverStyle.STRICT);
                for (int year : years) {
                    ChronoLocalDate date = calendar.date(LocalDate.of(year, 6, 1));
                    String text = f.format(date);
                    System.out.print(calendar + " " + tag + " " + style + " " + text + " ");
                    try {
                        System.out.println(LocalDate.parse(text, f));
                    } catch (DateTimeParseException ex) {
                        System.out.println(ex.getMessage());
                    }
                }
            }
        }
    }

    public static void main(String[] args) {
        check(JapaneseChronology.INSTANCE, 1873, 1913, 1927, 1989, 2019);
        check(MinguoChronology.INSTANCE, 1911, 1912);
        check(ThaiBuddhistChronology.INSTANCE, -543, -542);
        check(HijrahChronology.INSTANCE, 2024);
    }
}
