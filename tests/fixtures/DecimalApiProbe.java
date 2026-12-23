import java.math.BigDecimal;
import java.text.CompactNumberFormat;
import java.text.DecimalFormat;
import java.text.DecimalFormatSymbols;
import java.text.NumberFormat;
import java.text.ParsePosition;
import java.util.Locale;

public class DecimalApiProbe {
    static void strict(NumberFormat format, String valid, String invalid) {
        System.out.println(format.isStrict());
        format.setStrict(true);
        ParsePosition p = new ParsePosition(0);
        System.out.println(format.parse(valid, p) + " " + p.getIndex());
        System.out.println(format.isStrict() + " " + (format.parse(invalid, new ParsePosition(0)) == null));
    }

    public static void main(String[] args) throws Exception {
        DecimalFormatSymbols symbols = DecimalFormatSymbols.getInstance(Locale.US);
        DecimalFormatSymbols copy = (DecimalFormatSymbols) symbols.clone();
        System.out.println(copy.getLocale().equals(Locale.US));
        System.out.println(symbols.equals(copy) && symbols.hashCode() == copy.hashCode());
        copy.setInternationalCurrencySymbol("EUR");
        System.out.println(copy.getCurrency().getCurrencyCode() + " " + copy.getCurrencySymbol());
        System.out.println(!symbols.equals(copy));
        DecimalFormat f = new DecimalFormat("#,##0.00", symbols);
        DecimalFormat g = (DecimalFormat) f.clone();
        System.out.println(f.equals(g) && f.hashCode() == g.hashCode());
        g.setMultiplier(-3);
        g.setPositivePrefix("credit ");
        g.setPositiveSuffix(" units");
        g.setNegativePrefix("debit ");
        g.setNegativeSuffix(" units");
        System.out.println(g.getPositivePrefix() + g.getPositiveSuffix());
        System.out.println(g.getNegativePrefix() + g.getNegativeSuffix());
        System.out.println(g.getMultiplier() + " " + f.getMultiplier() + " " + !f.equals(g));
        System.out.println(g.format(4) + " " + g.format(-4.5));
        System.out.println(g.format(new BigDecimal("12.25")));
        System.out.println(g.parse("debit 12.00 units"));
        copy.setGroupingSeparator('_');
        copy.setDecimalSeparator(':');
        f.setDecimalFormatSymbols(copy);
        System.out.println(f.toLocalizedPattern());
        strict(f, "1_234:50", "12_34:50");
        CompactNumberFormat compact = (CompactNumberFormat)
                NumberFormat.getCompactNumberInstance(Locale.US, NumberFormat.Style.SHORT);
        CompactNumberFormat cloned = compact.clone();
        System.out.println(cloned.equals(compact) && cloned.hashCode() == compact.hashCode());
        cloned.setParseIntegerOnly(true);
        System.out.println(cloned.isParseIntegerOnly() + " " + compact.isParseIntegerOnly()
                + " " + cloned.isGroupingUsed());
        strict(compact, "2K", "2Kx");
    }
}
