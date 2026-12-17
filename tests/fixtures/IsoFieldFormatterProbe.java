import java.time.LocalDate;
import java.time.format.*;
import java.time.temporal.*;
import java.util.Locale;

public class IsoFieldFormatterProbe {
    static DateTimeFormatter formatter(TemporalField year, TemporalField period, TemporalField day) {
        return new DateTimeFormatterBuilder().appendValue(year, 4).appendLiteral('/')
                .appendValue(period, 2).appendLiteral('/').appendValue(day, 2)
                .toFormatter(Locale.ROOT).withResolverStyle(ResolverStyle.STRICT);
    }

    public static void main(String[] args) {
        DateTimeFormatter quarter = formatter(ChronoField.YEAR, IsoFields.QUARTER_OF_YEAR,
                IsoFields.DAY_OF_QUARTER);
        DateTimeFormatter week = formatter(IsoFields.WEEK_BASED_YEAR, IsoFields.WEEK_OF_WEEK_BASED_YEAR,
                ChronoField.DAY_OF_WEEK);
        for (LocalDate date : new LocalDate[]{LocalDate.of(2021, 1, 1), LocalDate.of(2024, 3, 31),
                LocalDate.of(2018, 12, 31), LocalDate.of(2023, 7, 1)}) {
            for (DateTimeFormatter f : new DateTimeFormatter[]{quarter, week}) {
                String text = f.format(date);
                System.out.println(text);
                System.out.println(LocalDate.parse(text, f));
            }
        }
        for (ResolverStyle style : ResolverStyle.values()) {
            try {
                System.out.println(LocalDate.parse("2023/01/91", quarter.withResolverStyle(style)));
            } catch (DateTimeParseException ex) {
                System.out.println(ex.getErrorIndex());
            }
        }
    }
}
