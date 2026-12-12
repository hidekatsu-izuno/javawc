import java.text.*;
import java.util.Locale;

public final class NumberFormatProbe {
    static void check(NumberFormat format, double value) throws Exception {
        String text = format.format(value);
        ParsePosition position = new ParsePosition(2);
        Number result = format.parse(">>" + text + "!", position);
        System.out.println(text + "/" + result + "/" + position.getIndex()
                + "/" + position.getErrorIndex() + "/" + format.isParseIntegerOnly());
        System.out.println(format.parse(text).getClass().getName() + "/" + format.parseObject(text));
    }

    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.US);
        Locale.setDefault(Locale.Category.FORMAT, Locale.FRANCE);
        check(NumberFormat.getInstance(), 1234.125);
        check(NumberFormat.getNumberInstance(), -1234.5);
        check(NumberFormat.getIntegerInstance(), 1234.5);
        check(NumberFormat.getPercentInstance(), 0.42);
        check(NumberFormat.getCurrencyInstance(), 1234.25);
        for (Locale locale : new Locale[]{Locale.US, Locale.GERMANY, Locale.JAPAN}) {
            check(NumberFormat.getPercentInstance(locale), -0.125);
            check(NumberFormat.getCurrencyInstance(locale), 1234.75);
            check(NumberFormat.getNumberInstance(locale), -12345.625);
            check(NumberFormat.getIntegerInstance(locale), -1234.625);
        }
        NumberFormat format = NumberFormat.getInstance(Locale.US);
        ParsePosition pos = new ParsePosition(1);
        System.out.println(format.parse("!bad", pos) + "/" + pos.getIndex() + "/" + pos.getErrorIndex());
        format.setParseIntegerOnly(true);
        System.out.println(format.parse("123.25"));
        format.setParseIntegerOnly(false);
        System.out.println(format.parse("123.25"));
        System.out.println(format.format((Object) Long.valueOf(9007199254740993L)));
        System.out.println(format.format((Object) Double.valueOf(-1.25)));
        try { format.parse("bad"); }
        catch (ParseException ex) { System.out.println(ex.getMessage() + "/" + ex.getErrorOffset()); }
        try { format.format("bad"); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        try { NumberFormat.getPercentInstance(null); }
        catch (NullPointerException ex) { System.out.println("null locale"); }
    }
}
