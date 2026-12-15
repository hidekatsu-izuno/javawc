import java.time.*;
import java.time.format.*;
import java.util.Locale;

public class DateLayoutProbe {
    static void check(DateTimeFormatter f, boolean time) {
        for (int year : new int[]{-10000, -1, 0, 1, 2024, 9999, 10000}) {
            LocalDateTime t = LocalDateTime.of(year, 2, 28, 23, 4, 5, 123456789);
            System.out.println(f.format(t));
        }
        LocalDateTime leap = LocalDateTime.of(2024, 2, 29, 12, 3, 4, 123456789);
        String text = f.withLocale(Locale.FRANCE).format(leap);
        System.out.println(text);
        for (ResolverStyle mode : ResolverStyle.values()) {
            DateTimeFormatter resolved = f.withResolverStyle(mode);
            try {
                System.out.println(LocalDate.from(resolved.parse(text)));
                if (time) System.out.println(LocalDateTime.from(resolved.parse(text)));
            } catch (DateTimeException e) {
                System.out.println(e.getClass().getName());
            }
        }
        System.out.println(new DateTimeFormatterBuilder().append(f).appendLiteral('!')
                .toFormatter().format(leap));
    }

    public static void main(String[] args) {
        check(DateTimeFormatter.ofPattern("dd/MM/uuuu"), false);
        check(DateTimeFormatter.ofPattern("MM.dd.yyyy", Locale.JAPAN), false);
        check(DateTimeFormatter.ofPattern("uuuuMMdd"), false);
        check(DateTimeFormatter.ofPattern("uuuu年MM月dd日 HH:mm"), true);
        check(DateTimeFormatter.ofPattern("dd-MM-uuuu'T'HH:mm:ss.SSSSSSSSS"), true);
        check(DateTimeFormatter.ofPattern("HH:mm:ss.S dd/MM/uuuu"), true);
        check(DateTimeFormatter.ofPattern("dd'😀'MM'😀'uuuu"), false);
        DateTimeFormatter fmt = DateTimeFormatter.ofPattern("dd/MM/uuuu HH:mm");
        for (String input : new String[]{"29/02/2024 00:00", "29/02/2023 11:22",
                "31/04/2024 24:00", "00/00/0000 23:59", "01-02-2024 03:04",
                "07/08/+10000 01:23", "07/08/-0001 01:23", "01/02/2024 25:60"}) {
            for (ResolverStyle mode : ResolverStyle.values()) {
                try {
                    System.out.println(LocalDateTime.parse(input, fmt.withResolverStyle(mode)));
                } catch (DateTimeParseException e) {
                    System.out.println("error " + e.getErrorIndex());
                }
            }
        }
        LocalTime t = LocalTime.of(23, 4, 5, 987654321);
        System.out.println(DateTimeFormatter.ofPattern("HHmmss.SSSSSS").format(t));
        try {
            System.out.println(fmt.format(t));
        } catch (DateTimeException e) {
            System.out.println(e.getMessage());
        }
        try {
            DateTimeFormatter.ofPattern("MM/dd/uuuu", null);
        } catch (NullPointerException e) {
            System.out.println(e.getMessage());
        }
        try {
            DateTimeFormatter.ofPattern("MM/dd/uuuu'");
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
    }
}
