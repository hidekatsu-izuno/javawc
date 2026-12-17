import java.time.*;
import java.time.chrono.*;
import java.time.format.*;
import java.time.temporal.ChronoField;
import java.util.Locale;
public class JapaneseFormatProbe {
    public static void main(String[] args) {
        JapaneseChronology j = JapaneseChronology.INSTANCE;
        for (String tag : new String[]{"ja-JP", "en-US", "zh-TW", "fr-FR", "th-TH"}) {
            Locale locale = Locale.forLanguageTag(tag);
            DateTimeFormatter f = DateTimeFormatter.ofPattern("G GGGG GGGGG y yy yyyy uuuu-MM-dd D DDD EEEE", locale);
            DateTimeFormatter fields = new DateTimeFormatterBuilder().appendValue(ChronoField.ERA)
                .appendLiteral('/').appendValue(ChronoField.YEAR_OF_ERA)
                .appendLiteral('/').appendValue(ChronoField.DAY_OF_YEAR).toFormatter(locale);
            System.out.println(j.getDisplayName(TextStyle.FULL,locale));
            for (JapaneseEra e : JapaneseEra.values()) {
                JapaneseDate d = j.dateYearDay(e, e == JapaneseEra.MEIJI ? 6 : 1, 1);
                System.out.println(d + " " + f.format(d));
                System.out.println(f.withChronology(j).format(LocalDate.from(d)));
                System.out.println(d.format(fields) + " " + d.format(DateTimeFormatter.ISO_LOCAL_DATE));
            }
        }
    }
}
