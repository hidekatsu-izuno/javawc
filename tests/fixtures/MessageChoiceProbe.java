import java.text.*;
import java.util.Locale;

public class MessageChoiceProbe {
    public static void main(String[] args) throws Exception {
        MessageFormat m = new MessageFormat("x{0,choice,0#none|1#one|1<{0,number,integer} items}!", Locale.US);
        System.out.println(m.toPattern());
        ChoiceFormat c = (ChoiceFormat)m.getFormats()[0];
        System.out.println(c.toPattern());
        for (double d : new double[]{Double.NaN, -1.0, 0, 1, 1.5, 1000}) {
            System.out.println(c.format(d));
            System.out.println(m.format(new Object[]{d}));
        }
        System.out.println(c.parse("one"));
        c.applyPattern("-∞#neg|0#zero|0<positive");
        System.out.println(m.toPattern());
        System.out.println(m.format(new Object[]{-12}));
        System.out.println(m.parse("xpositive!")[0]);
        ChoiceFormat custom = new ChoiceFormat("0#'a|b'|1#'c#d'|2#'e''f'|3#{1}");
        m.setFormatByArgumentIndex(0, custom);
        System.out.println(m.toPattern());
        for (long n = 0; n < 4; n++) {
            System.out.println(custom.format(n));
            System.out.println(m.format(new Object[]{n, "nested"}));
        }
        ParsePosition pos = new ParsePosition(1);
        System.out.println(custom.parse("x?", pos));
        System.out.println(pos.getIndex() + ":" + pos.getErrorIndex());
        try { custom.applyPattern("1#a|0#b"); }
        catch (IllegalArgumentException expected) { System.out.println("invalid"); }
        System.out.println(custom.format(0L));
    }
}
