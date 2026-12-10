import java.time.LocalDate;
import java.time.LocalTime;
import java.time.OffsetDateTime;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeFormatterBuilder;
import java.time.format.DateTimeParseException;
import java.time.temporal.ChronoField;
import java.time.temporal.TemporalAccessor;
import java.util.Locale;

public class DateTimeFormatterCompositionProbe {
    private static DateTimeFormatterBuilder builder() {
        return new DateTimeFormatterBuilder();
    }

    private static DateTimeFormatter traceFormat() {
        return builder().append(DateTimeFormatter.ISO_LOCAL_DATE)
                .appendLiteral(' ')
                .appendValue(ChronoField.HOUR_OF_DAY, 2)
                .appendLiteral(':')
                .appendValue(ChronoField.MINUTE_OF_HOUR, 2)
                .appendLiteral(':')
                .appendValue(ChronoField.SECOND_OF_MINUTE, 2)
                .appendFraction(ChronoField.NANO_OF_SECOND, 6, 6, true)
                .appendOffsetId()
                .toFormatter(Locale.ROOT);
    }

    private static void rejected(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + ":accepted");
        } catch (RuntimeException exception) {
            String suffix = exception instanceof DateTimeParseException
                    ? Integer.toString(((DateTimeParseException) exception).getErrorIndex())
                    : exception.getMessage();
            System.out.println(label + ":" + exception.getClass().getSimpleName() + ":" + suffix);
        }
    }

    public static void main(String[] args) {
        LocalDate date = LocalDate.of(2024, 5, 2);
        LocalTime time = LocalTime.of(9, 8, 7, 123456789);
        OffsetDateTime offset = OffsetDateTime.of(date, time, ZoneOffset.of("+05:30:15"));
        DateTimeFormatter trace = traceFormat();
        String traceText = trace.format(offset);
        System.out.println(traceText);
        System.out.println(OffsetDateTime.from(trace.parse(traceText)));
        System.out.println(trace.format(OffsetDateTime.of(date, time, ZoneOffset.UTC)));
        System.out.println(trace.format(OffsetDateTime.of(date, time.withNano(0), offset.getOffset())));
        rejected("short fraction", () -> trace.parse("2024-05-02 09:08:07.01Z"));
        rejected("missing offset minute", () -> trace.parse("2024-05-02 09:08:07.000001+05"));

        DateTimeFormatterBuilder sourceBuilder = builder().appendPattern("uuuu MMM dd");
        DateTimeFormatter source = sourceBuilder.toFormatter(Locale.US);
        DateTimeFormatter composed = builder().appendLiteral('[').append(source)
                .appendLiteral(']').toFormatter(Locale.FRENCH);
        sourceBuilder.appendLiteral('!');
        System.out.println(source.format(date));
        String text = composed.format(date);
        System.out.println(text);
        System.out.println(LocalDate.from(composed.parse(text)));
        System.out.println(sourceBuilder.toFormatter(Locale.US).format(date));

        DateTimeFormatter child = builder().parseCaseInsensitive().appendLiteral("foo")
                .toFormatter(Locale.ROOT);
        DateTimeFormatter caseFormat = builder().append(child).appendLiteral("BAR")
                .toFormatter(Locale.ROOT);
        System.out.println(caseFormat.parse("FOObar").isSupported(ChronoField.YEAR));
        DateTimeFormatter iso = builder().append(DateTimeFormatter.ISO_LOCAL_DATE)
                .appendLiteral('X').toFormatter(Locale.ROOT);
        rejected("ISO date case", () -> iso.parse("2024-05-02x"));

        DateTimeFormatter adjacent = builder().appendValue(ChronoField.YEAR)
                .appendValue(ChronoField.MONTH_OF_YEAR, 2)
                .appendValue(ChronoField.DAY_OF_MONTH, 2).toFormatter(Locale.ROOT);
        System.out.println(adjacent.format(date));
        System.out.println(LocalDate.from(adjacent.parse("-100502")));
        System.out.println(LocalDate.from(adjacent.parse("20240231")));

        DateTimeFormatter fraction = builder().appendFraction(ChronoField.SECOND_OF_MINUTE, 1, 3, true)
                .toFormatter(Locale.ROOT);
        System.out.println(fraction.format(LocalTime.of(0, 0, 30)));
        System.out.println(fraction.parse(".500").getLong(ChronoField.SECOND_OF_MINUTE));
        System.out.println(fraction.format(LocalTime.of(0, 0, 59)));
        DateTimeFormatter optional = builder().appendFraction(ChronoField.NANO_OF_SECOND, 0, 9, true)
                .toFormatter(Locale.ROOT);
        System.out.println("zero=" + optional.format(LocalTime.MIDNIGHT));
        System.out.println(optional.parse("").isSupported(ChronoField.NANO_OF_SECOND));
        System.out.println(optional.parse(".").getLong(ChronoField.NANO_OF_SECOND));
        DateTimeFormatter trailing = builder().appendValue(ChronoField.SECOND_OF_MINUTE)
                .appendFraction(ChronoField.NANO_OF_SECOND, 3, 3, false).toFormatter(Locale.ROOT);
        try {
            TemporalAccessor digits = trailing.parse("17100");
            System.out.println(digits.getLong(ChronoField.SECOND_OF_MINUTE) + ":"
                    + digits.getLong(ChronoField.NANO_OF_SECOND));
        } catch (DateTimeParseException exception) {
            System.out.println("adjacent fraction:" + exception.getErrorIndex());
        }

        DateTimeFormatter epoch = builder().appendValue(ChronoField.EPOCH_DAY).toFormatter(Locale.ROOT);
        System.out.println(LocalDate.from(epoch.parse(epoch.format(date))));
        DateTimeFormatter day = builder().appendValue(ChronoField.MILLI_OF_DAY).toFormatter(Locale.ROOT);
        System.out.println(LocalTime.from(day.parse(day.format(time))));
        DateTimeFormatter instant = builder().appendValue(ChronoField.INSTANT_SECONDS).toFormatter(Locale.ROOT);
        System.out.println(instant.parse("-9223372036854775808").getLong(ChronoField.INSTANT_SECONDS));

        ZonedDateTime region = offset.atZoneSameInstant(ZoneId.of("Europe/Paris"));
        DateTimeFormatter zoned = builder().append(DateTimeFormatter.ISO_ZONED_DATE_TIME)
                .appendLiteral('!').toFormatter(Locale.ROOT);
        System.out.println(ZonedDateTime.parse(zoned.format(region), zoned));
        DateTimeFormatter rfc = builder().append(DateTimeFormatter.RFC_1123_DATE_TIME)
                .appendLiteral('!').toFormatter(Locale.ROOT);
        System.out.println(rfc.format(region));
        System.out.println(ZonedDateTime.parse(rfc.format(region), rfc));
        DateTimeFormatter timeFormat = builder().append(DateTimeFormatter.ISO_LOCAL_TIME)
                .appendLiteral(';').toFormatter(Locale.ROOT);
        System.out.println(timeFormat.format(time));
        System.out.println(LocalTime.from(timeFormat.parse("09:08;")));

        rejected("width", () -> builder().appendValue(ChronoField.HOUR_OF_DAY, 0));
        rejected("fraction field", () -> builder().appendFraction(ChronoField.DAY_OF_MONTH, 1, 2, false));
        rejected("fraction min", () -> builder().appendFraction(ChronoField.NANO_OF_SECOND, -1, 2, false));
        rejected("fraction max", () -> builder().appendFraction(ChronoField.NANO_OF_SECOND, 1, 10, false));
        rejected("fraction widths", () -> builder().appendFraction(ChronoField.NANO_OF_SECOND, 2, 1, false));
        rejected("negative field", () -> builder().appendValue(ChronoField.YEAR, 4)
                .toFormatter(Locale.ROOT).format(LocalDate.of(-1, 1, 1)));
        rejected("missing field", () -> builder().appendValue(ChronoField.SECOND_OF_MINUTE)
                .toFormatter(Locale.ROOT).format(date));
        rejected("null formatter", () -> builder().append(null));
    }
}
