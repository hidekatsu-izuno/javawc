import java.math.BigDecimal;
import java.math.BigInteger;
import java.math.RoundingMode;
import java.text.DecimalFormat;
import java.text.DecimalFormatSymbols;
import java.text.NumberFormat;
import java.util.Locale;

public class DecimalExactProbe {
    static void show(NumberFormat format, Number value) {
        try {
            System.out.println(format.format(value));
        } catch (ArithmeticException expected) {
            System.out.println("rounding required");
        }
    }

    public static void main(String[] args) {
        DecimalFormatSymbols symbols = DecimalFormatSymbols.getInstance(Locale.US);
        BigInteger big = new BigInteger("9007199254740993");
        show(NumberFormat.getInstance(Locale.US), big);
        show(NumberFormat.getCurrencyInstance(Locale.US), new BigDecimal("-9007199254740993.125"));
        for (String pattern : new String[] {"#,##0.00;(#,##0.00)", "0.0%", "0.00‰",
                                             "0.00E00", "##0.###E0"}) {
            DecimalFormat format = new DecimalFormat(pattern, symbols);
            System.out.println(pattern);
            show(format, big);
            show(format, new BigInteger("-12345678901234567890123456789012345678901234567890"));
            for (String input : new String[] {"0", "-0.00001", "0.0005", "0.005", "9.9999",
                    "999.9999999", "9007199254740993.125", "1.2345E+400", "1.2345E-400"}) {
                show(format, new BigDecimal(input));
            }
        }
        DecimalFormat format = new DecimalFormat("0.00", symbols);
        for (RoundingMode mode : RoundingMode.values()) {
            System.out.println(mode);
            format.setRoundingMode(mode);
            for (String input : new String[] {"2.675", "-2.675", "1.125", "0.00001", "-0.00001",
                    "0.005", "0.015", "0.09999", "99.995", "1.0000", "123.49501"}) {
                show(format, new BigDecimal(input));
            }
        }
        format.setMaximumIntegerDigits(4);
        show(format, big);
        show(format, new BigDecimal("12E+1000"));
        format.setMaximumFractionDigits(400);
        show(format, new BigDecimal("1E-360"));
    }
}
