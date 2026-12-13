import java.time.LocalDate;
import java.time.format.DateTimeFormatter;
import java.util.Locale;

public class NarrowDateTextProbe {
    public static void main(String[] args) {
        for (Locale locale : new Locale[] {Locale.JAPAN, Locale.US, Locale.FRANCE,
                Locale.CHINA, Locale.forLanguageTag("ru-RU"), Locale.forLanguageTag("ar-EG")}) {
            DateTimeFormatter fmt = DateTimeFormatter.ofPattern("MMMMM LLLLL EEEEE ccccc", locale);
            for (int m = 1; m <= 12; ++m) {
                System.out.println(fmt.format(LocalDate.of(2024, m, m)));
            }
        }
        for (String pattern : new String[]{"uuuu-MMMMM-dd", "uuuu-MM-dd EEEEE"}) {
            DateTimeFormatter fmt = DateTimeFormatter.ofPattern(pattern, Locale.JAPAN);
            for (int m = 10; m <= 12; ++m) {
                LocalDate date = LocalDate.of(2024, m, 23);
                String text = fmt.format(date);
                System.out.println(text);
                System.out.println(LocalDate.parse(text, fmt));
            }
        }
    }
}
