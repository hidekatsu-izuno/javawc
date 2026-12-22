import java.awt.Font;
import java.awt.font.*;
import java.text.AttributedString;

public class FontDirectionProbe {
    static Font font;
    static final FontRenderContext frc = new FontRenderContext(null, true, true);
    static TextLayout layout(String value, boolean rtl, int embedding, float ratio) {
        AttributedString text = new AttributedString("!" + value + "!");
        text.addAttribute(TextAttribute.FONT, font);
        text.addAttribute(TextAttribute.RUN_DIRECTION, rtl ? TextAttribute.RUN_DIRECTION_RTL : TextAttribute.RUN_DIRECTION_LTR);
        text.addAttribute(TextAttribute.JUSTIFICATION, ratio);
        if (embedding != 0) text.addAttribute(TextAttribute.BIDI_EMBEDDING, embedding, 2, 5);
        return new TextLayout(text.getIterator(null, 1, value.length()+1), frc);
    }
    static void inspect(TextLayout line) {
        System.out.print(line.isLeftToRight() + " " + Math.round(line.getVisibleAdvance()*10) + " ");
        for (int i = -1; i <= line.getCharacterCount(); i++) System.out.print(line.getCharacterLevel(i));
        System.out.println();
        for (int i = 0; i < line.getCharacterCount(); i++) {
            TextHitInfo hit = TextHitInfo.leading(i);
            System.out.print(Math.round(line.getCaretInfo(hit)[0]*10) + "/" + line.getVisualOtherHit(hit) + " ");
        }
        System.out.println();
    }
    public static void main(String[] args) throws Exception {
        font = Font.createFont(Font.TRUETYPE_FONT,
                FontDirectionProbe.class.getResourceAsStream("/DejaVuSans.ttf")).deriveFont(18f);
        for (boolean rtl : new boolean[]{false, true}) {
            for (String text : new String[]{"abc אב 12", "אב abc  ", "123 45", "אב 12 אב  "}) {
                inspect(layout(text, rtl, 0, 1f));
            }
            for (int embedding : new int[]{1, -1, -2, 2}) inspect(layout("Aabcאב", rtl, embedding, 1f));
        }
        AttributedString digits = new AttributedString("!12345!");
        digits.addAttribute(TextAttribute.FONT, font);
        digits.addAttribute(TextAttribute.NUMERIC_SHAPING, NumericShaper.getShaper(NumericShaper.ARABIC));
        TextLayout shaped = new TextLayout(digits.getIterator(null, 1, 6), frc);
        TextLayout arabic = new TextLayout("١٢٣٤٥", font, frc);
        System.out.println(Math.abs(shaped.getAdvance() - arabic.getAdvance()) < .01f);
        System.out.println(digits.getIterator().setIndex(1) == '1');
        TextMeasurer measurer = new TextMeasurer(digits.getIterator(null, 1, 6), frc);
        System.out.println(Math.abs(measurer.getAdvanceBetween(1, 6) - arabic.getAdvance()) < .01f);
        for (float ratio : new float[]{0f, .5f, 1f}) {
            for (boolean rtl : new boolean[]{false, true}) {
                TextLayout line = layout(rtl ? "אב אב  " : "AB AB  ", rtl, 0, ratio);
                TextLayout wide = line.getJustifiedLayout(line.getVisibleAdvance() + 20);
                System.out.println(Math.round(wide.getAdvance() - line.getAdvance()) + " "
                        + Math.round(wide.getVisibleAdvance() - line.getVisibleAdvance()));
                inspect(wide);
                try {
                    wide.getJustifiedLayout(100);
                    System.out.println("repeat");
                } catch (Error expected) { System.out.println(expected.getMessage()); }
            }
        }
    }
}
