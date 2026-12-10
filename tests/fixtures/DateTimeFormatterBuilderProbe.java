import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.ZoneId;
import java.time.ZonedDateTime;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeFormatterBuilder;
import java.time.format.DateTimeParseException;
import java.time.temporal.ChronoField;
import java.util.Locale;

public final class DateTimeFormatterBuilderProbe {
    private static void date(String label, DateTimeFormatter fmt, String text) {
        try {
            System.out.println(label + "=" + LocalDate.from(fmt.parse(text)));
        } catch (DateTimeParseException e) {
            System.out.println(label + "=error@" + e.getErrorIndex());
        }
    }

    public static void main(String[] args) {
        LocalDate value = LocalDate.of(2000, 2, 8);
        DateTimeFormatterBuilder builder = new DateTimeFormatterBuilder();
        System.out.println("fluent=" + (builder == builder.parseCaseInsensitive()
            .appendPattern("dd MMM uuuu").appendLiteral('!')));
        DateTimeFormatter initial = builder.toFormatter(Locale.US);
        builder.parseCaseSensitive().appendLiteral(" End");
        DateTimeFormatter changed = builder.toFormatter(Locale.US);
        System.out.println("original-format=" + initial.format(value));
        System.out.println("changed-format=" + changed.format(value));
        date("case-insensitive", initial, "08 fEB 2000!");
        date("case-sensitive-tail", changed, "08 fEB 2000! end");
        date("exact-tail", changed, "08 fEB 2000! End");
        date("original-end", initial, "08 Feb 2000! End");
        date("mixed", new DateTimeFormatterBuilder().parseCaseSensitive()
            .appendLiteral("GO ").parseCaseInsensitive().appendPattern("dd MMM uuuu")
            .toFormatter(Locale.US), "go 08 feb 2000");

        Locale saved = Locale.getDefault(Locale.Category.FORMAT);
        Locale.setDefault(Locale.Category.FORMAT, Locale.FRANCE);
        try {
            DateTimeFormatter localized = new DateTimeFormatterBuilder().appendPattern("dd MMMM uuuu").toFormatter();
            System.out.println("default-locale=" + localized.getLocale() + ":" + localized.format(value));
        } finally {
            Locale.setDefault(Locale.Category.FORMAT, saved);
        }

        DateTimeFormatter adjacent = new DateTimeFormatterBuilder().appendPattern("uuuu")
            .appendPattern("MM").appendPattern("dd").toFormatter(Locale.US);
        date("adjacent", adjacent, "20000208");
        date("plus", adjacent, "+123450208");
        date("negative", adjacent, "-00050208");
        date("plus-short", adjacent, "+20000208");
        date("unsigned-long", adjacent, "123450208");
        DateTimeFormatter repeat = new DateTimeFormatterBuilder().appendPattern("uuuu-MM")
            .appendLiteral('-').appendPattern("MM-dd").toFormatter(Locale.US);
        System.out.println("repeat-format=" + repeat.format(value));
        date("repeat", repeat, "2000-02-02-08");
        date("repeat-conflict", repeat, "2000-02-03-08");

        DateTimeFormatter zone = new DateTimeFormatterBuilder().parseCaseInsensitive()
            .appendPattern("uuuu-MM-dd HH:mm VV").toFormatter(Locale.US);
        ZonedDateTime region = ZonedDateTime.parse("2024-02-05 10:30 america/new_york", zone);
        System.out.println("region=" + region.getZone() + ":" + region.toEpochSecond());
        DateTimeFormatter timed = new DateTimeFormatterBuilder().appendPattern("uuuu-MM-dd HH:mm")
            .toFormatter(Locale.US).withZone(ZoneId.of("UTC"));
        System.out.println("override=" + timed.parse("2024-01-02 13:14").getLong(ChronoField.INSTANT_SECONDS));
        System.out.println("time=" + timed.format(LocalDateTime.of(2024, 1, 2, 13, 14)));

        DateTimeFormatterBuilder malformed = new DateTimeFormatterBuilder().appendPattern("uuuu");
        try {
            malformed.appendPattern("-dd-j");
        } catch (IllegalArgumentException e) {
            System.out.println("invalid=" + e.getMessage());
        }
        System.out.println("kept-prefix=" + malformed.toFormatter(Locale.US).format(value));
        try {
            malformed.appendPattern(null);
        } catch (NullPointerException e) {
            System.out.println("null-pattern=" + e.getMessage());
        }
        try {
            malformed.toFormatter(null);
        } catch (NullPointerException e) {
            System.out.println("null-locale=" + e.getMessage());
        }
        System.out.println("empty=" + new DateTimeFormatterBuilder().toFormatter().format(value));
    }
}
