import java.text.DecimalFormat;
import java.text.DecimalFormatSymbols;
import java.text.FieldPosition;
import java.text.NumberFormat;
import java.util.Locale;

public final class DecimalFormatProbe {
    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        Locale.setDefault(Locale.Category.DISPLAY, Locale.ITALY);
        Locale.setDefault(Locale.Category.FORMAT, Locale.FRANCE);
        System.out.println(Locale.getDefault() + ":" + Locale.getDefault(Locale.Category.DISPLAY)
                + ":" + Locale.getDefault(Locale.Category.FORMAT));
        System.out.println(Locale.Category.values()[0] + ":" + Locale.Category.valueOf("FORMAT").ordinal());
        System.out.println(new DecimalFormat().format(1234.125));
        Locale.setDefault(Locale.Category.FORMAT, Locale.US);
        for (String pattern : new String[] {
                "#,###", "0000.00", "#,##0.00;(#,##0.00)", "0%", "'q='0.00", "¤0.00"
        }) {
            NumberFormat format = new DecimalFormat(pattern);
            System.out.println(pattern + ":" + format.format(-1234567890123456789L)
                    + ":" + format.format(0L) + ":" + format.format(-0.0)
                    + ":" + format.format(1.25) + ":" + format.format(Double.POSITIVE_INFINITY));
        }
        DecimalFormat french = new DecimalFormat("#,##0.00", DecimalFormatSymbols.getInstance(Locale.FRANCE));
        System.out.println(french.format(-12345L) + ":" + french.format(0.0125));
        DecimalFormatSymbols symbols = DecimalFormatSymbols.getInstance(Locale.US);
        symbols.setGroupingSeparator('_');
        symbols.setDecimalSeparator('/');
        DecimalFormat custom = new DecimalFormat("#,##0.00", symbols);
        symbols.setGroupingSeparator('!');
        DecimalFormatSymbols firstCopy = custom.getDecimalFormatSymbols();
        firstCopy.setMinusSign('~');
        System.out.println(custom.format(-1234L));
        custom.setDecimalFormatSymbols(firstCopy);
        firstCopy.setMinusSign('^');
        System.out.println(custom.format(-1234L));
        custom.applyPattern("0000.0");
        StringBuffer output = new StringBuffer("prefix=");
        System.out.println((output == custom.format(21L, output, new FieldPosition(0))) + ":" + output);
        System.out.println(new DecimalFormat().format(1234.125));
        try {
            custom.applyPattern("0.0.0");
        } catch (IllegalArgumentException error) {
            System.out.println(error.getClass().getSimpleName());
        }
        System.out.println(custom.format(13L));
        DecimalFormatSymbols local = DecimalFormatSymbols.getInstance(Locale.US);
        local.setDigit('?');
        local.setZeroDigit('०');
        local.setGroupingSeparator('_');
        local.setDecimalSeparator('/');
        local.setMinusSign('~');
        local.setPatternSeparator('|');
        local.setPercent('p');
        local.setPerMill('m');
        local.setExponentSeparator("exp");
        custom.setDecimalFormatSymbols(local);
        for (String pattern : new String[] {
                "?_??०/००|~?_??०/००", "'?_/p|'०/०p", "०m", "०/०exp००", "०'/'", "०%"
        }) {
            custom.applyLocalizedPattern(pattern);
            System.out.println(pattern + ":" + custom.format(1234L) + ":" + custom.format(-12L));
        }
        custom.applyPattern("0.00");
        System.out.println(custom.format(12L));
    }
}
