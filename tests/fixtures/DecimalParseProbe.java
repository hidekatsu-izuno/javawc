import java.text.*;
import java.util.Locale;
import java.math.BigDecimal;

public final class DecimalParseProbe {
    static void check(DecimalFormat format, String... samples) throws Exception {
        System.out.println(format.isParseBigDecimal());
        format.setParseBigDecimal(true);
        System.out.println(format.isParseBigDecimal());
        for (String sample : samples) {
            ParsePosition pos = new ParsePosition(1);
            BigDecimal result = (BigDecimal) format.parse(":" + sample + "!", pos);
            System.out.println(result.toPlainString() + "/" + result.scale() + "/" + pos.getIndex());
        }
        format.setParseBigDecimal(false);
        System.out.println(format.parse(samples[0]).getClass().getName());
    }

    public static void main(String[] args) throws Exception {
        check((DecimalFormat) NumberFormat.getNumberInstance(Locale.US),
                "1.200", "0.00", "-0.0", "1.200E3", "123456789.123456789123456789",
                "9,007,199,254,740,993", "-42.625");
        check((DecimalFormat) NumberFormat.getPercentInstance(Locale.US),
                "0%", "1%", "10%", "100%", "100.0%", "100.00%", "123.45%", "12.500%");
        check((DecimalFormat) NumberFormat.getCurrencyInstance(Locale.US), "$12.3400");
        check(new DecimalFormat("0.00‰", DecimalFormatSymbols.getInstance(Locale.GERMANY)),
                "10,0‰", "0,123‰");
    }
}
