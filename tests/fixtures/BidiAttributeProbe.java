import java.awt.font.TextAttribute;
import java.text.AttributedString;
import java.text.Bidi;

public class BidiAttributeProbe {
    public static void main(String[] args) {
        AttributedString text = new AttributedString("abcde");
        text.addAttribute(TextAttribute.RUN_DIRECTION, TextAttribute.RUN_DIRECTION_RTL);
        Bidi rtl = new Bidi(text.getIterator());
        System.out.println(rtl.getBaseLevel());
        System.out.println(rtl.getLevelAt(0));
        text.addAttribute(TextAttribute.RUN_DIRECTION, TextAttribute.RUN_DIRECTION_LTR);
        text.addAttribute(TextAttribute.BIDI_EMBEDDING, Integer.valueOf(-1), 1, 4);
        Bidi mixed = new Bidi(text.getIterator());
        System.out.println(mixed.getRunCount());
        for (int i = 0; i < mixed.getLength(); i++) System.out.println(mixed.getLevelAt(i));
        System.out.println(TextAttribute.WEIGHT_BOLD.floatValue());
        System.out.println(TextAttribute.SUPERSCRIPT_SUB.intValue());
    }
}
