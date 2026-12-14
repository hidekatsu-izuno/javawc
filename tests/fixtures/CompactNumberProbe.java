import java.math.BigDecimal;
import java.math.BigInteger;
import java.text.CompactNumberFormat;
import java.text.FieldPosition;
import java.text.NumberFormat;
import java.text.ParsePosition;
import java.util.Locale;

public class CompactNumberProbe {
    static void parse(CompactNumberFormat fmt, String text) {
        ParsePosition p = new ParsePosition(1);
        Number n = fmt.parse("_" + text + "!", p);
        System.out.println(text + " => " + n + " " + p.getIndex() + " " + p.getErrorIndex());
    }

    public static void main(String[] args) {
        for (NumberFormat.Style style : NumberFormat.Style.values()) {
            System.out.println(NumberFormat.Style.valueOf(style.name()));
            for (String tag : new String[]{"en-US", "ja-JP", "fr-FR", "ru", "de-DE", "hi-IN", "zh-CN"}) {
                CompactNumberFormat fmt = (CompactNumberFormat)NumberFormat.getCompactNumberInstance(
                        Locale.forLanguageTag(tag), style);
                System.out.println(tag + " " + fmt.getMaximumIntegerDigits() + " " + fmt.getGroupingSize()
                        + " " + fmt.getRoundingMode() + " " + fmt.isGroupingUsed());
                for (int places : new int[]{0, 2}) {
                    fmt.setMaximumFractionDigits(places);
                    for (double value : new double[]{0, 1.25, -12.5, 999.5, 1000, 1234, 1500,
                            1999, 2500, 999999, 1000000, 1267890}) {
                        System.out.print("[" + fmt.format(value) + "]");
                    }
                    System.out.println();
                }
                System.out.println(fmt.format(new BigDecimal("-123456.75")));
                System.out.println(fmt.format(new BigInteger("1000000000000000000")));
            }
            CompactNumberFormat fmt = (CompactNumberFormat)NumberFormat.getCompactNumberInstance(Locale.US, style);
            for (int places : new int[]{0, 2}) {
                fmt.setMaximumFractionDigits(places);
                for (long value : new long[]{999, 1000, 1250, 1500, 999499, 999500, 999999, 1000000, Long.MAX_VALUE}) {
                    parse(fmt, fmt.format(value));
                }
            }
            for (NumberFormat.Field id : new NumberFormat.Field[]{NumberFormat.Field.INTEGER,
                    NumberFormat.Field.SIGN, NumberFormat.Field.SUFFIX,
                    NumberFormat.Field.PREFIX, NumberFormat.Field.FRACTION}) {
                FieldPosition pos = new FieldPosition(id);
                StringBuffer b = new StringBuffer("ab");
                fmt.format(-1234L, b, pos);
                System.out.println(b + " " + id + " " + pos.getBeginIndex() + " " + pos.getEndIndex());
            }
            for (boolean exact : new boolean[]{false, true}) {
                fmt.setParseBigDecimal(exact);
                for (String t : new String[]{"1E3K", "-1.25K", "-0K", "1.001K", "1.12345K", "1Kxxx"}) {
                    parse(fmt, t);
                }
            }
            parse(fmt, fmt.format(1234L));
            parse(fmt, "xyz");
        }
        System.out.println(NumberFormat.getCompactNumberInstance().getClass().getName());
    }
}
