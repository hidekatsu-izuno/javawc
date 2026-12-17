import java.time.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.Locale;

public class SignStyleProbe {
    static DateTimeFormatter year(int min, int max, SignStyle style) {
        return new DateTimeFormatterBuilder().appendValue(ChronoField.YEAR, min, max, style)
                .toFormatter(Locale.ROOT);
    }
    static void parse(DateTimeFormatter f, String text) {
        try {
            System.out.println(text + "=" + f.parse(text).getLong(ChronoField.YEAR));
        } catch (DateTimeParseException e) {
            System.out.println(text + " error " + e.getErrorIndex());
        }
    }
    public static void main(String[] args) {
        for (SignStyle style : SignStyle.values()) {
            System.out.println(style + "/" + style.ordinal() + "/" + (SignStyle.valueOf(style.name()) == style));
            DateTimeFormatter f = year(2, 4, style);
            for (int value : new int[]{0, 5, -5, 99, 100, -100, 9999, 10000, -10000}) {
                try {
                    System.out.println(f.format(Year.of(value)));
                } catch (DateTimeException e) {
                    System.out.println(e.getMessage());
                }
            }
            for (String text : new String[]{"", "+", "-", "1", "+1", "-1", "00", "-00", "+00",
                    "01", "+01", "-01", "001", "+001", "-001", "12345", "-12345", "+12345"}) {
                parse(f, text);
            }
            for (int[] bounds : new int[][]{{0,0},{0,2},{1,20},{3,2},{20,20}}) {
                try {
                    year(bounds[0], bounds[1], style);
                    throw new AssertionError();
                } catch (IllegalArgumentException e) {
                    System.out.println(e.getMessage());
                }
            }
        }
        try { year(2,3,null); } catch (NullPointerException e) { System.out.println(e.getMessage()); }
        DateTimeFormatter compact = new DateTimeFormatterBuilder()
                .appendValue(ChronoField.YEAR, 4, 9, SignStyle.EXCEEDS_PAD)
                .appendValue(ChronoField.MONTH_OF_YEAR, 2, 2, SignStyle.NOT_NEGATIVE)
                .appendValue(ChronoField.DAY_OF_MONTH, 2).toFormatter(Locale.ROOT);
        for (int y : new int[]{-12345, -1, 0, 2024, 12345}) {
            String text = compact.format(LocalDate.of(y, 1, 31));
            System.out.println(text + "/" + LocalDate.parse(text, compact));
        }
        DateTimeFormatter week = new DateTimeFormatterBuilder()
                .appendValue(IsoFields.WEEK_BASED_YEAR, 4, 9, SignStyle.ALWAYS)
                .appendLiteral('/').appendValue(IsoFields.WEEK_OF_WEEK_BASED_YEAR, 2)
                .appendLiteral('/').appendValue(ChronoField.DAY_OF_WEEK).toFormatter(Locale.ROOT);
        String text = week.format(LocalDate.of(2021, 1, 1));
        System.out.println(text + "/" + LocalDate.parse(text, week));
    }
}
