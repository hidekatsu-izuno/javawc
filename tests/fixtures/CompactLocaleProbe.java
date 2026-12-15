import java.text.CompactNumberFormat;
import java.text.DecimalFormatSymbols;
import java.text.NumberFormat;
import java.util.Locale;

public class CompactLocaleProbe {
    public static void main(String[] args) {
        for (String tag : args) {
            Locale locale = Locale.forLanguageTag(tag);
            for (String style : new String[]{"SHORT", "LONG", "CUSTOM"}) {
                NumberFormat fmt = style.equals("CUSTOM")
                    ? new CompactNumberFormat("#,##0", DecimalFormatSymbols.getInstance(locale),
                        new String[]{"", "", "", "{one:0A few:0B other:0C}", "00K", "000K", "0M"},
                        "one:i % 10 = 1 and i % 100 != 11;few:n = 2..4")
                    : NumberFormat.getCompactNumberInstance(locale, NumberFormat.Style.valueOf(style));
                for (int digits : new int[]{0, 2}) {
                    fmt.setMaximumFractionDigits(digits);
                    StringBuilder b = new StringBuilder(tag).append(" ").append(style).append(" ").append(digits);
                    for (double n : new double[]{0, -1000, 999.5, 1000, 1050, 1250, 1500, 2000, 2500, 3000,
                            5000, 11000, 21000, 999499, 999500, 999999, 1000000, 2000000, 5000000,
                            21000000, 1000000000, 1000000000000L}) {
                        b.append('|').append(fmt.format(n));
                    }
                    System.out.println(b);
                }
            }
        }
    }
}
