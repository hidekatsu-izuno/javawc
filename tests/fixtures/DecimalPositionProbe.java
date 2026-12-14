import java.math.BigDecimal;
import java.math.BigInteger;
import java.text.DecimalFormat;
import java.text.DecimalFormatSymbols;
import java.text.FieldPosition;
import java.text.MessageFormat;
import java.text.NumberFormat.Field;
import java.util.Locale;

public class DecimalPositionProbe {
    private static final Field[] FIELDS = {
        Field.INTEGER, Field.FRACTION, Field.EXPONENT, Field.DECIMAL_SEPARATOR, Field.SIGN,
        Field.GROUPING_SEPARATOR, Field.EXPONENT_SYMBOL, Field.PERCENT, Field.PERMILLE,
        Field.CURRENCY, Field.EXPONENT_SIGN
    };

    static void check(DecimalFormat format, Number number, FieldPosition pos) {
        pos.setBeginIndex(50);
        pos.setEndIndex(51);
        StringBuffer result = new StringBuffer("💬");
        format.format(number, result, pos);
        System.out.println(result + " " + pos.getBeginIndex() + " " + pos.getEndIndex());
    }

    static void test(String pattern, Number number) {
        DecimalFormat format = new DecimalFormat(pattern, DecimalFormatSymbols.getInstance(Locale.US));
        check(format, number, new FieldPosition(0));
        check(format, number, new FieldPosition(1));
        check(format, number, new FieldPosition(2));
        check(format, number, new FieldPosition(MessageFormat.Field.ARGUMENT, 0));
        for (Field field : FIELDS) check(format, number, new FieldPosition(field, 0));
    }

    public static void main(String[] args) {
        for (Field field : FIELDS) System.out.println(field);
        test("#,##0.##%", -12.345);
        test("#,##0.##%", 1234L);
        test("#,##0.##%", Double.NaN);
        test("#,##0.##%", Double.NEGATIVE_INFINITY);
        test("¤0.00E00", new BigDecimal("-0.00012345678"));
        test("'💵'¤¤#,##0.00", new BigInteger("9007199254740993"));
        test("'%'0.###‰", -0.125);
        test("#,##0.00;(#,##0.00)", -123456789L);
        test("0.00E00", 12345.678);
        DecimalFormat f = new DecimalFormat("#,##0.00", DecimalFormatSymbols.getInstance(Locale.GERMANY));
        FieldPosition p = new FieldPosition(Field.FRACTION);
        StringBuffer b = new StringBuffer("x");
        f.format(12345L, b, p);
        System.out.println(b + " " + p.getBeginIndex() + " " + p.getEndIndex());
        f.format(-0.25, b, p);
        System.out.println(b + " " + p.getBeginIndex() + " " + p.getEndIndex());
    }
}
