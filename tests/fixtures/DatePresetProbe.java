import java.time.*;
import java.time.format.*;
import java.util.Locale;

public class DatePresetProbe {
    static void check(DateTimeFormatter f) {
        for (int y : new int[]{-10000, -1, 0, 1, 2024, 9999, 10000}) {
            LocalDateTime t = LocalDateTime.of(y, 2, 28, 23, 4, 5, 123999999);
            System.out.println(f.format(t));
        }
        LocalDateTime t = LocalDateTime.of(2024, 2, 29, 0, 1, 2, 1000000);
        String text = f.withLocale(Locale.FRANCE).format(t);
        System.out.println(text);
        System.out.println(LocalDate.from(f.parse(text)));
        if (text.length() > 10) System.out.println(LocalDateTime.from(f.parse(text)));
        System.out.println(new DateTimeFormatterBuilder().append(f).appendLiteral('!').toFormatter().format(t));
    }

    public static void main(String[] args) {
        String local = "uuuu-MM-dd";
        check(DateTimeFormatter.ofPattern(local));
        check(DateTimeFormatter.ofPattern("uuuu-MM-dd", Locale.JAPAN));
        try {
            System.out.println(DateTimeFormatter.ofPattern("yyyy-MM-dd", null));
        } catch (NullPointerException e) {
            System.out.println(e.getMessage());
        }
        check(DateTimeFormatter.ofPattern("yyyy-MM-dd"));
        check(DateTimeFormatter.ofPattern("uuuu-MM-dd'T'HH:mm:ss"));
        check(DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm:ss"));
        check(DateTimeFormatter.ofPattern("uuuu-MM-dd'T'HH:mm:ss.SSS"));
        check(DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm:ss.SSS"));
        check(DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm:ss"));
        check(DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss"));
        check(DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm:ss.SSS"));
        check(DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss.SSS"));
        String dynamic = new String("uuuu-MM-dd");
        check(DateTimeFormatter.ofPattern(dynamic));
        LocalDate date = LocalDate.of(2024, 2, 29);
        DateTimeFormatter optional = DateTimeFormatter.ofPattern("uuuu-MM-dd['T'HH:mm]");
        System.out.println(optional.format(date));
        System.out.println(optional.format(date.atTime(12, 34)));
        try {
            System.out.println(DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm:ss").format(date));
        } catch (DateTimeException e) {
            System.out.println(e.getMessage());
        }
        try {
            DateTimeFormatter.ofPattern("uuuu]");
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
        DateTimeFormatter stamp = DateTimeFormatter.ofPattern("uuuu-MM-dd'T'HH:mm:ss.SSS");
        for (String input : new String[]{
                "0000-02-29T00:00:00.000", "2024-02-29T23:59:59.999",
                "2024-02-29T24:00:00.000", "2024-13-01T01:02:03.004",
                "2024-02-29T01:02:03.04", "2024-02-29T01:02:03.004!",
                "2024-02-29T01:02:03.00a", "2024/02/29T01:02:03.000"}) {
            try {
                System.out.println(LocalDateTime.parse(input, stamp));
            } catch (DateTimeParseException e) {
                System.out.println(e.getErrorIndex());
            }
        }
        System.out.println(Instant.from(stamp.withZone(ZoneOffset.UTC)
                .parse("2024-02-29T01:02:03.004")));
        Locale original = Locale.getDefault(Locale.Category.FORMAT);
        try {
            Locale.setDefault(Locale.Category.FORMAT, Locale.FRANCE);
            System.out.println(DateTimeFormatter.ofPattern("uuuu-MM-dd").getLocale());
            Locale.setDefault(Locale.Category.FORMAT, Locale.US);
            System.out.println(DateTimeFormatter.ofPattern("uuuu-MM-dd").getLocale());
        } finally {
            Locale.setDefault(Locale.Category.FORMAT, original);
        }
        DateTimeFormatter first = DateTimeFormatter.ofPattern("uuuu-MM-dd");
        System.out.println(first == DateTimeFormatter.ofPattern("uuuu-MM-dd"));
        System.out.println(LocalDate.parse("2023-02-29", first));
        try {
            System.out.println(LocalDate.parse("2023-02-29", first.withResolverStyle(ResolverStyle.STRICT)));
        } catch (DateTimeParseException e) {
            System.out.println(e.getErrorIndex());
        }
    }
}
