import java.text.MessageFormat;
import java.text.ParsePosition;
import java.util.Locale;

public class MessageCompactProbe {
    public static void main(String[] args) {
        String pattern = "short={0,number,compact_short}; long={1,NUMBER, Compact_Long }";
        for (String tag : new String[]{"en-US", "fr-FR", "ja-JP", "de-DE", "zh-CN", "ru", "hi-IN"}) {
            MessageFormat fmt = new MessageFormat(pattern, Locale.forLanguageTag(tag));
            System.out.println(tag + " " + fmt.toPattern());
            for (Number n : new Number[]{0, -1250, 999.5, 1000L, 1500, 2500, 999499,
                    999500, 1000000, 25000000L, Long.MAX_VALUE}) {
                String text = fmt.format(new Object[]{n, n});
                ParsePosition p = new ParsePosition(2);
                Object[] values = fmt.parse(">>" + text + "!", p);
                System.out.println(text + " " + p.getIndex() + "/" + p.getErrorIndex()
                        + (values == null ? " null" : " " + values[0] + "/" + values[1]));
            }
            fmt.setLocale(Locale.JAPAN);
            Object[] values = {1234567, 1234567};
            System.out.println(fmt.format(values));
            fmt.applyPattern(pattern);
            System.out.println(fmt.format(values));
            System.out.println(fmt.format(new Object[]{null}));
            ParsePosition p = new ParsePosition(0);
            System.out.println((fmt.parse("short=oops", p) == null) + "/" + p.getErrorIndex());
        }
    }
}
