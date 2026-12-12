import java.time.*;
import java.time.chrono.IsoChronology;
import java.time.format.*;
import java.util.Locale;

public class LocalizedStyleProbe {
    private static String pattern(FormatStyle date, FormatStyle time, Locale locale) {
        return DateTimeFormatterBuilder.getLocalizedDateTimePattern(date, time, IsoChronology.INSTANCE, locale);
    }

    public static void main(String[] args) {
        LocalDateTime value = LocalDateTime.of(2024, 2, 29, 14, 5, 26);
        DateTimeFormatter us = DateTimeFormatter.ofLocalizedDateTime(FormatStyle.SHORT).withLocale(Locale.US);
        System.out.println(us.getChronology() == IsoChronology.INSTANCE);
        System.out.println(us.getResolverStyle());
        for (Locale locale : new Locale[]{Locale.US, Locale.FRANCE, Locale.GERMANY, Locale.JAPAN, Locale.forLanguageTag("fi-FI")}) {
            for (FormatStyle date : FormatStyle.values()) {
                System.out.println(pattern(date, null, locale));
                System.out.println(pattern(null, date, locale));
                for (FormatStyle time : FormatStyle.values()) {
                    System.out.println(pattern(date, time, locale));
                }
                DateTimeFormatter d = DateTimeFormatter.ofLocalizedDate(date).withLocale(locale);
                System.out.println(d.format(value));
                if (date == FormatStyle.MEDIUM || date == FormatStyle.SHORT) {
                    System.out.println(DateTimeFormatter.ofLocalizedTime(date).withLocale(locale).format(value));
                    DateTimeFormatter combined = DateTimeFormatter.ofLocalizedDateTime(FormatStyle.LONG, date)
                            .withLocale(locale);
                    System.out.println(combined.format(value));
                }
            }
            DateTimeFormatter changed = us.withLocale(locale);
            System.out.println(changed.format(value));
            System.out.println(LocalDateTime.parse(changed.format(value), changed));
        }
        System.out.println(us.format(value));
        try { pattern(null, null, Locale.US); throw new AssertionError(); }
        catch (IllegalArgumentException e) { System.out.println(e.getClass().getSimpleName()); }
        try { DateTimeFormatter.ofLocalizedDate(null); throw new AssertionError(); }
        catch (NullPointerException e) { System.out.println(e.getClass().getSimpleName()); }
    }
}
