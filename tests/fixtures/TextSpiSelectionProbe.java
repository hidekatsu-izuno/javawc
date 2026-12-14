import java.text.*;
import java.util.Locale;

public final class TextSpiSelectionProbe {
    static int providers;
    public static final class Breaks extends TextSpiProbe.Words {
        public BreakIterator getWordInstance(Locale l) {
            providers |= 1;
            return BreakIterator.getWordInstance(Locale.UK);
        }
    }
    public static final class Order extends TextSpiProbe.Ordering {
        public Collator getInstance(Locale l) {
            providers |= 2;
            return Collator.getInstance(Locale.UK);
        }
    }
    public static final class Dates extends TextSpiProbe.Dates {
        public DateFormat getDateTimeInstance(int d, int t, Locale l) {
            if (d == DateFormat.LONG && t == DateFormat.SHORT) providers |= 4;
            return new SimpleDateFormat("yyyy HH", Locale.UK);
        }
    }
    public static final class Months extends TextSpiProbe.DateSymbols {
        public DateFormatSymbols getInstance(Locale l) {
            providers |= 8;
            return new DateFormatSymbols(Locale.UK);
        }
    }
    public static final class Decimals extends TextSpiProbe.DecimalSymbols {
        public DecimalFormatSymbols getInstance(Locale l) {
            providers |= 16;
            return new DecimalFormatSymbols(Locale.UK);
        }
    }

    public static void main(String[] args) {
        System.setProperty("java.locale.providers", "SPI,CLDR");
        System.out.println(NumberFormat.getNumberInstance(Locale.US).format(5L));
        System.out.println(NumberFormat.getIntegerInstance(Locale.FRANCE).format(5L));
        System.out.println(NumberFormat.getNumberInstance(Locale.UK).format(5L));
        BreakIterator.getWordInstance(Locale.FRANCE);
        Collator.getInstance(Locale.FRANCE);
        DateFormat.getDateTimeInstance(DateFormat.LONG, DateFormat.SHORT, Locale.FRANCE);
        DateFormatSymbols.getInstance(Locale.FRANCE);
        DecimalFormatSymbols.getInstance(Locale.FRANCE);
        System.out.println(providers);
        Locale.setDefault(Locale.Category.FORMAT, Locale.US);
        System.out.println(NumberFormat.getCurrencyInstance().format(5L));
    }
}
