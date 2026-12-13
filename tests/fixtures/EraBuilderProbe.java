import java.time.LocalDate;
import java.time.format.*;
import java.time.temporal.*;
import java.util.Locale;

public class EraBuilderProbe {
    public static void main(String[] args) {
        for (TextStyle style : TextStyle.values()) {
            DateTimeFormatter date = new DateTimeFormatterBuilder()
                .appendText(ChronoField.ERA, style).appendLiteral(' ')
                .appendValue(ChronoField.YEAR_OF_ERA).appendLiteral('-')
                .appendValue(ChronoField.MONTH_OF_YEAR,2).appendLiteral('-')
                .appendValue(ChronoField.DAY_OF_MONTH,2)
                .toFormatter(Locale.US).withResolverStyle(ResolverStyle.STRICT);
            for (LocalDate d : new LocalDate[]{LocalDate.of(0,2,29),LocalDate.of(2025,4,3)}) {
                String text = date.format(d);
                System.out.println(text);
                System.out.println(LocalDate.parse(text,date));
            }
            DateTimeFormatter names = new DateTimeFormatterBuilder()
                .appendText(ChronoField.DAY_OF_WEEK,style).appendLiteral(' ')
                .appendText(ChronoField.MONTH_OF_YEAR,style)
                .toFormatter(Locale.JAPAN);
            System.out.println(names.format(LocalDate.of(2025,11,17)));
        }
        DateTimeFormatter insensitive = new DateTimeFormatterBuilder().parseCaseInsensitive()
            .appendText(ChronoField.ERA).appendPattern(" y-MM-dd").toFormatter(Locale.US);
        String bce = insensitive.format(LocalDate.of(-42,3,5));
        System.out.println(bce);
        System.out.println(LocalDate.parse(bce.toLowerCase(Locale.US),insensitive));
        DateTimeFormatter numeric = new DateTimeFormatterBuilder()
            .appendValue(ChronoField.ERA).appendPattern(" y-MM-dd").toFormatter(Locale.US);
        for (String text : new String[]{"0 1-02-29","1 1-01-01","2 4-03-01"}) {
            try { System.out.println(LocalDate.parse(text,numeric)); }
            catch (DateTimeParseException ex) { System.out.println(ex.getMessage()); }
        }
        try { new DateTimeFormatterBuilder().appendText(ChronoField.ERA,(TextStyle)null); }
        catch (NullPointerException ex) { System.out.println(ex); }
    }
}
