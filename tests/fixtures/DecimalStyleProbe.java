import java.time.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.*;

public class DecimalStyleProbe {
    static void describe(DecimalStyle style) {
        System.out.println(style + "/" + style.hashCode() + "/" + style.getZeroDigit()
                + style.getPositiveSign() + style.getNegativeSign() + style.getDecimalSeparator());
    }
    public static void main(String[] args) {
        DecimalStyle plain = DecimalStyle.STANDARD;
        describe(plain);
        System.out.println(plain == DecimalStyle.of(Locale.US));
        System.out.println(DecimalStyle.ofDefaultLocale().equals(DecimalStyle.of(Locale.getDefault(Locale.Category.FORMAT))));
        Set<Locale> available = DecimalStyle.getAvailableLocales();
        System.out.println(available.contains(Locale.US));
        System.out.println(available.contains(Locale.FRANCE));
        available.clear();
        System.out.println(DecimalStyle.getAvailableLocales().contains(Locale.US));
        for (Locale locale : new Locale[]{Locale.US, Locale.FRANCE, Locale.GERMANY, Locale.JAPAN,
                Locale.forLanguageTag("ar-EG"), Locale.forLanguageTag("en-US-u-nu-thai"),
                Locale.forLanguageTag("fr-FR-u-nu-latn"), Locale.forLanguageTag("en-US-u-nu-arab"),
                Locale.forLanguageTag("fa-IR-u-nu-arabext"), Locale.forLanguageTag("de-DE-u-nu-deva"),
                Locale.forLanguageTag("ar-EG-u-nu-latn"), Locale.forLanguageTag("en-US-u-nu-fullwide")}) {
            DecimalStyle style = DecimalStyle.of(locale);
            describe(style);
            java.text.DecimalFormatSymbols symbols = java.text.DecimalFormatSymbols.getInstance(locale);
            System.out.println(symbols.getZeroDigit() + "/" + symbols.getGroupingSeparator()
                    + "/" + symbols.getDecimalSeparator() + "/" + symbols.getMinusSign());
            System.out.println(style == DecimalStyle.of(locale));
        }
        DecimalStyle custom = plain.withZeroDigit('\u0660').withPositiveSign('P')
                .withNegativeSign('M').withDecimalSeparator(',');
        describe(custom);
        System.out.println(custom == custom.withZeroDigit('\u0660'));
        System.out.println(custom.equals(plain) + "/" + custom.equals(null) + "/" + custom.equals("x"));
        DateTimeFormatter base = new DateTimeFormatterBuilder()
                .appendLiteral("2024-").appendValue(ChronoField.YEAR, 4, 9, SignStyle.ALWAYS)
                .appendPattern("-MM-dd HH:mm:ss").appendFraction(ChronoField.NANO_OF_SECOND, 1, 9, true)
                .appendOffsetId().toFormatter(Locale.US);
        DateTimeFormatter styled = base.withDecimalStyle(custom);
        System.out.println(base.getDecimalStyle() == plain);
        System.out.println(styled.getDecimalStyle() == custom);
        System.out.println(styled == styled.withDecimalStyle(custom.withZeroDigit('0').withZeroDigit('\u0660')));
        for (int year : new int[]{-1, 2024, 12345}) {
            OffsetDateTime value = OffsetDateTime.of(year, 3, 15, 12, 34, 56, 123000000, ZoneOffset.ofHoursMinutes(5,30));
            DateTimeFormatter f = styled.withLocale(Locale.JAPAN).withResolverStyle(ResolverStyle.STRICT)
                    .withChronology(java.time.chrono.IsoChronology.INSTANCE);
            System.out.println(f.getDecimalStyle());
            String text = f.format(value);
            System.out.println(text);
            System.out.println(OffsetDateTime.parse(text, f));
            System.out.println(base.format(value));
        }
        LocalDate day = LocalDate.of(2024, 2, 29);
        for (DateTimeFormatter f : new DateTimeFormatter[]{DateTimeFormatter.ISO_LOCAL_DATE,
                DateTimeFormatter.ofPattern("uuuuMMdd"), DateTimeFormatter.ofPattern("uuuu-MM-dd")}) {
            String ascii = f.format(day);
            DateTimeFormatter other = f.withDecimalStyle(custom);
            String text = other.format(day);
            System.out.println(text + "/" + LocalDate.parse(text, other));
            try { LocalDate.parse(ascii, other); throw new AssertionError(); }
            catch (DateTimeParseException ex) { System.out.println(ex.getErrorIndex()); }
        }
        DateTimeFormatter isoWeek = DateTimeFormatter.ISO_WEEK_DATE.withDecimalStyle(custom);
        String week = isoWeek.format(LocalDate.of(2021, 1, 1));
        System.out.println(week + "/" + LocalDate.parse(week, isoWeek));
        try { base.withDecimalStyle(null); } catch (NullPointerException ex) { System.out.println(ex.getMessage()); }
        try { DecimalStyle.of(null); } catch (NullPointerException ex) { System.out.println(ex.getMessage()); }
    }
}
