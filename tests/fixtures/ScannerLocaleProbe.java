import java.text.DecimalFormat;
import java.text.DecimalFormatSymbols;
import java.text.NumberFormat;
import java.util.Locale;
import java.util.Scanner;

public class ScannerLocaleProbe {
    private static void check(Locale locale, String text, StringBuilder result) {
        try (Scanner scanner = new Scanner(text).useLocale(locale)) {
            result.append('[').append(text).append(' ');
            boolean integer = scanner.hasNextInt();
            boolean floating = scanner.hasNextDouble();
            boolean decimal = scanner.hasNextBigDecimal();
            result.append(integer ? 'i' : '-').append(floating ? 'd' : '-').append(decimal ? 'b' : '-');
            if (integer) result.append(scanner.nextInt());
            else if (decimal) result.append(scanner.nextBigDecimal().toPlainString());
            else if (floating) result.append(Double.doubleToLongBits(scanner.nextDouble()));
            result.append(']');
        }
    }

    public static void main(String[] args) {
        for (String tag : args) {
            Locale locale = Locale.forLanguageTag(tag);
            DecimalFormat format = (DecimalFormat) NumberFormat.getInstance(locale);
            DecimalFormatSymbols symbols = format.getDecimalFormatSymbols();
            StringBuilder result = new StringBuilder(tag);
            for (String value : new String[] {
                    format.format(12345), format.format(-12345), format.format(12345.125),
                    format.format(-12345.125), symbols.getNaN(), symbols.getInfinity(),
                    format.format(Double.NEGATIVE_INFINITY), "-123", "-123.5", "NaN", "+Infinity"
            }) check(locale, value, result);
            System.out.println(result);
        }
    }
}
