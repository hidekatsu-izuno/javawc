import java.time.*;
import java.time.chrono.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.Locale;

public class HijrahFormatProbe {
    public static void main(String[] args) {
        HijrahChronology h = HijrahChronology.INSTANCE;
        for (String tag : new String[]{"en-US", "ar-SA", "ja-JP", "zh-TW", "fr-FR", "th-TH"}) {
            Locale locale = Locale.forLanguageTag(tag);
            System.out.println(h.getDisplayName(TextStyle.FULL,locale));
            DateTimeFormatter f = DateTimeFormatter.ofPattern("G GGGG GGGGG uuuu-MM-dd yyyy D DDD EEEE", locale);
            DateTimeFormatter b = new DateTimeFormatterBuilder().appendValue(ChronoField.YEAR)
                .appendLiteral('/').appendValue(ChronoField.MONTH_OF_YEAR)
                .appendLiteral('/').appendValue(ChronoField.DAY_OF_MONTH).toFormatter(locale);
            DateTimeFormatter m = DateTimeFormatter.ofPattern("MMM MMMM MMMMM LLL LLLL LLLLL",locale);
            for (int month=1; month<=12; month++) {
                HijrahDate d = h.date(1445,month,1);
                System.out.println(f.format(d));
                System.out.println(f.withChronology(h).format(LocalDate.from(d)));
                System.out.println(b.format(d)+" "+d.format(DateTimeFormatter.ISO_LOCAL_DATE));
                System.out.println(m.format(d));
            }
        }
    }
}
