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
    static void lines(String value, int start, int end, boolean styled) {
        AttributedString p = new AttributedString("!" + value + "!");
        p.addAttribute(TextAttribute.FONT, font);
        if (styled) p.addAttribute(TextAttribute.FOREGROUND, java.awt.Color.BLUE, start+1, start+2);
        TextMeasurer m = new TextMeasurer(p.getIterator(null, 1, value.length()+1), frc);
        inspect(m.getLayout(start+1, end+1));
        LineBreakMeasurer wrap = new LineBreakMeasurer(p.getIterator(null, 1, value.length()+1), frc);
        wrap.setPosition(start+1);
        inspect(wrap.nextLayout(10000, end+1, false));
    }
    static void joining(boolean styled) {
        AttributedString p = new AttributedString("!بببب!");
        p.addAttribute(TextAttribute.FONT, font);
        if (styled) p.addAttribute(TextAttribute.FOREGROUND, java.awt.Color.BLUE, 2, 4);
        TextMeasurer measure = new TextMeasurer(p.getIterator(null, 1, 5), frc);
        LineBreakMeasurer wrap = new LineBreakMeasurer(p.getIterator(null, 1, 5), frc);
        for (int start = 1; start <= 4; start++) {
            for (int limit = start + 1; limit <= 5; limit++) {
                wrap.setPosition(start);
                TextLayout line = measure.getLayout(start, limit);
                TextLayout wrapped = wrap.nextLayout(1000, limit, false);
                System.out.println("joining " + styled + " " + start + " " + limit + " "
                        + Math.round(measure.getAdvanceBetween(start, limit)*64) + " "
                        + Math.round(line.getAdvance()*64) + " " + Math.round(wrapped.getAdvance()*64)
                        + " " + Math.round(line.getBounds().getWidth()*64));
            }
        }
    }
    static void contextualDigits(String prefix, NumericShaper paragraph, NumericShaper later) {
        AttributedString p = new AttributedString("!" + prefix + "12345!");
        p.addAttribute(TextAttribute.FONT, font);
        p.addAttribute(TextAttribute.FOREGROUND, java.awt.Color.BLUE, 4, 6);
        if (paragraph != null) p.addAttribute(TextAttribute.NUMERIC_SHAPING, paragraph);
        if (later != null) p.addAttribute(TextAttribute.NUMERIC_SHAPING, later, 3, 8);
        TextMeasurer measure = new TextMeasurer(p.getIterator(null, 1, 8), frc);
        TextLayout line = measure.getLayout(3, 8);
        LineBreakMeasurer wrap = new LineBreakMeasurer(p.getIterator(null, 1, 8), frc);
        wrap.setPosition(3);
        TextLayout wrapped = wrap.nextLayout(1000);
        System.out.println("digits " + Math.round(measure.getAdvanceBetween(3, 8)*64) + " "
                + Math.round(line.getAdvance()*64) + " " + Math.round(wrapped.getAdvance()*64)
                + " " + p.getIterator().setIndex(3));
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
        TextLayout a = new TextLayout("same", font, frc);
        TextLayout b = new TextLayout("same", font, frc);
        System.out.println(a.equals(a) + " " + a.equals(b) + " " + a.equals((Object)b)
                + " " + a.equals(null) + " " + a.equals(layout("same", true, 0, 1f)));
        NumericShaper contextual = NumericShaper.getContextualShaper(NumericShaper.ARABIC);
        NumericShaper always = NumericShaper.getShaper(NumericShaper.ARABIC);
        contextualDigits("ب ", contextual, null);
        contextualDigits("A ", contextual, always);
        contextualDigits("A ", null, always);
        contextualDigits("A ", NumericShaper.getContextualShaper(NumericShaper.ARABIC, NumericShaper.ARABIC), null);
        AttributedString digits = new AttributedString("!12345!");
        digits.addAttribute(TextAttribute.FONT, font);
        digits.addAttribute(TextAttribute.NUMERIC_SHAPING, NumericShaper.getShaper(NumericShaper.ARABIC));
        TextLayout shaped = new TextLayout(digits.getIterator(null, 1, 6), frc);
        TextLayout arabic = new TextLayout("١٢٣٤٥", font, frc);
        System.out.println(Math.abs(shaped.getAdvance() - arabic.getAdvance()) < .01f);
        System.out.println(digits.getIterator().setIndex(1) == '1');
        TextMeasurer measurer = new TextMeasurer(digits.getIterator(null, 1, 6), frc);
        System.out.println(Math.abs(measurer.getAdvanceBetween(1, 6) - arabic.getAdvance()) < .01f);
        for (boolean styled : new boolean[]{false, true}) {
            joining(styled);
            lines("abc אב גד", 4, 6, styled);
            lines("אב abc גד", 3, 6, styled);
            lines("אב abc גד", 3, 7, styled);
            lines("abc אב 12 ד", 7, 9, styled);
            lines("אב ab 12 גד", 3, 8, styled);
            lines("abc אב גד", 3, 7, styled);
        }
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
