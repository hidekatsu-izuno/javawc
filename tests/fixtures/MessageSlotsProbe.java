import java.text.*;
import java.util.Locale;

public class MessageSlotsProbe {
    static class Box extends Format {
        public StringBuffer format(Object o, StringBuffer b, FieldPosition p) {
            return b.append("[").append(o).append("]");
        }
        public Object parseObject(String s, ParsePosition p) {
            int i = p.getIndex();
            int end = s.indexOf(']', i);
            if (end <= i || s.charAt(i) != '[') return null;
            p.setIndex(end + 1);
            return s.substring(i + 1, end);
        }
    }
    public static void main(String[] args) {
        MessageFormat m = new MessageFormat("{2}/{0}/{2}/{3}", Locale.US);
        Object[] values = {"a", "b", "c", null};
        Box box = new Box();
        m.setFormat(0, box);
        System.out.println(m.format(values));
        System.out.println(m.getFormats()[0] == box);
        System.out.println(m.getFormatsByArgumentIndex()[2] == null);
        m.setFormatByArgumentIndex(2, box);
        m.setFormatByArgumentIndex(-1, null);
        m.setFormatByArgumentIndex(4, null);
        Format[] copy = m.getFormatsByArgumentIndex();
        System.out.println(copy.length + ":" + (copy[1] == null) + ":" + (copy[2] == box));
        copy[2] = null;
        System.out.println(m.format(values));
        m.setFormats(new Format[]{null, box});
        System.out.println(m.format(values));
        m.setFormatsByArgumentIndex(new Format[]{null, box, box, box, box});
        System.out.println(m.format(values));
        System.out.println(m.format(new Object[]{"x"}));
        for (int i : new int[]{-1, 4, 9, 10}) {
            try { m.setFormat(i, box); }
            catch (ArrayIndexOutOfBoundsException expected) { System.out.println("bounds"); }
        }
        m.applyPattern("{0,number,integer} {1,date,yyyy-MM-dd} {0,number,000}");
        Format[] formats = m.getFormats();
        for (Format f : formats) System.out.println(f.getClass().getName());
        System.out.println(m.getFormatsByArgumentIndex()[0] == formats[2]);
        ((DecimalFormat) formats[2]).applyPattern("00000");
        System.out.println(m.format(new Object[]{7}));
        System.out.println(m.toPattern());
        MessageFormat copyOfMessage = (MessageFormat)m.clone();
        ((DecimalFormat)copyOfMessage.getFormats()[2]).applyPattern("00");
        copyOfMessage.setFormat(0, box);
        System.out.println(copyOfMessage.format(new Object[]{7}));
        System.out.println(m.format(new Object[]{7}));
        m.setFormatByArgumentIndex(0, null);
        System.out.println(m.toPattern());
        System.out.println(m.format(new Object[]{7.25}));
        m.applyPattern("{0,number}|{1}|{2,number}|{1}!");
        m.setFormat(0, null);
        m.setFormatByArgumentIndex(1, box);
        System.out.println(m.toPattern());
        ParsePosition pos = new ParsePosition(1);
        Object[] parsed = m.parse(":abc|[x]|23|[y]!", pos);
        for (Object o : parsed) System.out.println(o);
        System.out.println(pos.getIndex() + ":" + pos.getErrorIndex());
        pos.setIndex(0);
        System.out.println(m.parse("abc|bad|23|[y]!", pos) == null);
        System.out.println(pos.getIndex() + ":" + pos.getErrorIndex());
        m.applyPattern("{0,number,000.00;[000.00]}");
        System.out.println(m.toPattern());
        DecimalFormat decimal = (DecimalFormat)m.getFormats()[0];
        decimal.setMinimumIntegerDigits(4);
        System.out.println(decimal.toPattern() + " " + m.toPattern());
        m.setFormat(0, NumberFormat.getPercentInstance(Locale.US));
        System.out.println(m.toPattern());
        m.setFormat(0, new SimpleDateFormat("yyyy", Locale.US));
        System.out.println(m.toPattern());
        m.applyPattern("{0}{0}{0}{0}{0}{0}{0}{0}{0}{0}{0}");
        m.applyPattern("none");
        for (int i : new int[]{0, 19, 20}) {
            try { m.setFormat(i, box); }
            catch (ArrayIndexOutOfBoundsException expected) { System.out.println("bounds " + i); }
        }
        System.out.println(m.getFormats().length + ":" + m.getFormatsByArgumentIndex().length);
    }
}
