import java.text.*;
import java.util.Locale;

public final class TextSpiSelectionProbe {
    static int providers;
    static final Locale PARENT = Locale.forLanguageTag("qaa");
    static final Locale CHILD = Locale.forLanguageTag("qaa-ZZ");
    static Locale[] advertised() {
        return new Locale[]{Locale.FRANCE, PARENT};
    }
    public static final class ParentNumbers extends java.text.spi.NumberFormatProvider {
        public Locale[] getAvailableLocales() { return new Locale[]{PARENT, Locale.US, Locale.ENGLISH}; }
        public NumberFormat getNumberInstance(Locale l) {
            return new DecimalFormat(CHILD.equals(l) ? "0000" : "00000");
        }
        public NumberFormat getIntegerInstance(Locale l) { return getNumberInstance(l); }
        public NumberFormat getPercentInstance(Locale l) { return getNumberInstance(l); }
        public NumberFormat getCurrencyInstance(Locale l) { return getNumberInstance(l); }
    }
    public static final class Breaks extends TextSpiProbe.Words {
        public Locale[] getAvailableLocales() { return advertised(); }
        public BreakIterator getWordInstance(Locale l) {
            providers |= 1;
            return BreakIterator.getWordInstance(Locale.UK);
        }
    }
    public static final class Order extends TextSpiProbe.Ordering {
        public Locale[] getAvailableLocales() { return advertised(); }
        public Collator getInstance(Locale l) {
            providers |= 2;
            return Collator.getInstance(Locale.UK);
        }
    }
    public static final class Dates extends TextSpiProbe.Dates {
        public Locale[] getAvailableLocales() { return advertised(); }
        public DateFormat getDateTimeInstance(int d, int t, Locale l) {
            if (d == DateFormat.LONG && t == DateFormat.SHORT) providers |= 4;
            return new SimpleDateFormat("yyyy HH", Locale.UK);
        }
    }
    public static final class Months extends TextSpiProbe.DateSymbols {
        public Locale[] getAvailableLocales() { return advertised(); }
        public DateFormatSymbols getInstance(Locale l) {
            providers |= 8;
            return new DateFormatSymbols(Locale.UK);
        }
    }
    public static final class Decimals extends TextSpiProbe.DecimalSymbols {
        public Locale[] getAvailableLocales() { return advertised(); }
        public DecimalFormatSymbols getInstance(Locale l) {
            providers |= 16;
            return new DecimalFormatSymbols(Locale.UK);
        }
    }

    static void inventory(Locale[] locales) {
        int parent = 0, france = 0, child = 0;
        String[] names = new String[locales.length];
        int index = 0;
        for (Locale l : locales) {
            names[index++] = l.getLanguage() + "|" + l.getScript() + "|" + l.getCountry()
                    + "|" + l.getVariant() + "|" + l.hasExtensions();
            if (l.equals(PARENT)) parent++;
            if (l.equals(Locale.FRANCE)) france++;
            if (l.equals(CHILD)) child++;
        }
        System.out.println(locales.length + "/" + parent + "/" + france + "/" + child);
        java.util.Arrays.sort(names);
        for (String name : names) System.out.println(name);
    }

    public static void main(String[] args) {
        if (args.length == 0) System.setProperty("java.locale.providers", "SPI,CLDR");
        else if (!"default".equals(args[0])) System.setProperty("java.locale.providers", args[0]);
        System.out.println(NumberFormat.getNumberInstance(Locale.US).format(5L));
        System.out.println(NumberFormat.getIntegerInstance(Locale.FRANCE).format(5L));
        System.out.println(NumberFormat.getNumberInstance(Locale.UK).format(5L));
        BreakIterator.getWordInstance(Locale.FRANCE);
        Collator.getInstance(Locale.FRANCE);
        DateFormat.getDateTimeInstance(DateFormat.LONG, DateFormat.SHORT, Locale.FRANCE);
        DateFormatSymbols.getInstance(Locale.FRANCE);
        DecimalFormatSymbols.getInstance(Locale.FRANCE);
        System.out.println(providers);
        providers = 0;
        System.out.println(NumberFormat.getNumberInstance(CHILD).format(5L));
        BreakIterator.getWordInstance(CHILD);
        Collator.getInstance(CHILD);
        DateFormat.getDateTimeInstance(DateFormat.LONG, DateFormat.SHORT, CHILD);
        DateFormatSymbols.getInstance(CHILD);
        DecimalFormatSymbols.getInstance(CHILD);
        System.out.println(providers);
        inventory(Locale.getAvailableLocales());
        inventory(NumberFormat.getAvailableLocales());
        inventory(DateFormat.getAvailableLocales());
        inventory(DateFormatSymbols.getAvailableLocales());
        inventory(DecimalFormatSymbols.getAvailableLocales());
        inventory(BreakIterator.getAvailableLocales());
        inventory(Collator.getAvailableLocales());
        Locale.setDefault(Locale.Category.FORMAT, Locale.US);
        System.out.println(NumberFormat.getCurrencyInstance().format(5L));
    }
}
