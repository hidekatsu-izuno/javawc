import java.text.*;
import java.text.spi.*;
import java.util.Locale;
import java.util.ServiceLoader;
import java.util.spi.LocaleServiceProvider;

public final class TextSpiProbe {
    static Locale[] locales() {
        return new Locale[] {Locale.FRANCE, Locale.forLanguageTag("en-US-u-ca-buddhist")};
    }

    public static final class Numbers extends NumberFormatProvider {
        public Locale[] getAvailableLocales() { return new Locale[] {Locale.FRANCE, Locale.US}; }
        public NumberFormat getNumberInstance(Locale l) { return new DecimalFormat("000"); }
        public NumberFormat getPercentInstance(Locale l) { return new DecimalFormat("0%"); }
        public NumberFormat getIntegerInstance(Locale l) { return new DecimalFormat("00"); }
        public NumberFormat getCurrencyInstance(Locale l) { return new DecimalFormat("'$'00"); }
    }

    public static class Words extends BreakIteratorProvider {
        public Locale[] getAvailableLocales() { return locales(); }
        public BreakIterator getCharacterInstance(Locale l) { return BreakIterator.getCharacterInstance(l); }
        public BreakIterator getWordInstance(Locale l) { return BreakIterator.getWordInstance(l); }
        public BreakIterator getLineInstance(Locale l) { return BreakIterator.getLineInstance(l); }
        public BreakIterator getSentenceInstance(Locale l) { return BreakIterator.getSentenceInstance(l); }
    }

    public static class Ordering extends CollatorProvider {
        public Locale[] getAvailableLocales() { return locales(); }
        public Collator getInstance(Locale l) { return Collator.getInstance(l); }
    }

    public static class Dates extends DateFormatProvider {
        public Locale[] getAvailableLocales() { return locales(); }
        public DateFormat getDateInstance(int d, Locale l) { return new SimpleDateFormat("yyyy", l); }
        public DateFormat getTimeInstance(int t, Locale l) { return new SimpleDateFormat("HH", l); }
        public DateFormat getDateTimeInstance(int d, int t, Locale l) { return new SimpleDateFormat("yyyy HH", l); }
    }

    public static class DateSymbols extends DateFormatSymbolsProvider {
        public Locale[] getAvailableLocales() { return locales(); }
        public DateFormatSymbols getInstance(Locale l) { return new DateFormatSymbols(l); }
    }

    public static class DecimalSymbols extends DecimalFormatSymbolsProvider {
        public Locale[] getAvailableLocales() { return locales(); }
        public DecimalFormatSymbols getInstance(Locale l) { return new DecimalFormatSymbols(l); }
    }

    static void check(LocaleServiceProvider provider) {
        System.out.println(provider.getClass().getSuperclass().getName());
        System.out.println(provider.isSupportedLocale(Locale.US));
        System.out.println(provider.isSupportedLocale(Locale.forLanguageTag("en-US-u-nu-thai")));
        System.out.println(provider.isSupportedLocale(Locale.FRANCE));
        System.out.println(provider.isSupportedLocale(Locale.ENGLISH));
        try {
            provider.isSupportedLocale(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null rejected");
        }
    }

    public static void main(String[] args) {
        Locale us = Locale.US;
        System.out.println(us == us.stripExtensions());
        System.out.println(Locale.forLanguageTag("de-DE-u-nu-arab").stripExtensions().toLanguageTag());
        NumberFormatProvider numbers = ServiceLoader.load(NumberFormatProvider.class).iterator().next();
        BreakIteratorProvider words = new Words();
        CollatorProvider ordering = new Ordering();
        DateFormatProvider dates = new Dates();
        DateFormatSymbolsProvider months = new DateSymbols();
        DecimalFormatSymbolsProvider decimal = new DecimalSymbols();
        check(numbers);
        check(words);
        check(ordering);
        check(dates);
        check(months);
        check(decimal);
        System.out.println(numbers.getNumberInstance(us).format(5L));
        System.out.println(numbers.getIntegerInstance(us).format(5L));
        System.out.println(numbers.getPercentInstance(us).format(5L));
        System.out.println(numbers.getCurrencyInstance(us).format(5L));
        BreakIterator it = words.getCharacterInstance(us);
        it.setText("word");
        System.out.println(it.next());
        System.out.println(ordering.getInstance(us).compare("a", "z") < 0);
        System.out.println(((SimpleDateFormat) dates.getDateTimeInstance(0, 1, us)).toPattern());
        System.out.println(months.getInstance(us).getMonths()[0]);
        System.out.println(decimal.getInstance(us).getDecimalSeparator());
    }
}
