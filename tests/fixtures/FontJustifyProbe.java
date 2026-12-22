import java.awt.Font;
import java.awt.font.*;
import java.text.AttributedString;

public class FontJustifyProbe {
    static final FontRenderContext context = new FontRenderContext(null, true, true);
    static Font font;
    static void probe(String text, TextLayout layout, int change) {
        TextLayout line = layout.getJustifiedLayout(layout.getVisibleAdvance() + change);
        System.out.print(text + " " + change + " " + Math.round(line.getAdvance() - layout.getAdvance())
                + "/" + Math.round(line.getVisibleAdvance() - layout.getVisibleAdvance()));
        for (int i = 0; i < text.length(); i++) {
            TextHitInfo hit = TextHitInfo.leading(i);
            float[] before = layout.getCaretInfo(hit);
            float[] after = line.getCaretInfo(hit);
            System.out.print(" " + Math.round((after[0]-before[0])*100) + "/" + Math.round((after[2]-before[2])*100));
        }
        System.out.println(" paired=" + (text.length() > 1 && line.getCaretShapes(1)[1] != null));
    }
    public static void main(String[] args) throws Exception {
        font = Font.createFont(Font.TRUETYPE_FONT, FontJustifyProbe.class.getResourceAsStream("/test.ttf")).deriveFont(20f);
        for (String text : new String[]{"日本語", "A漢字B", "漢A字", "한글", "あいう", "abc",
                "字", "漢 字", "漢　字", "日本語  ", "A B C", " A B", "A\u00a0B", "﨑A﨑",
                "A 😀B", "A e\u0301B", "A B😀", "A 😀 B", "A 😀 B  ", "😀 A B", " A B C"}) {
            TextLayout layout = new TextLayout(text, font, context);
            probe(text, layout, 24);
            probe(text, layout, -4);
        }
        for (String text : new String[]{" A B", " A B C", "  A B"}) {
            TextLayout layout = new TextLayout(text, font, context);
            probe(text, layout, 100);
            probe(text, layout, -12);
        }
        for (String text : new String[]{" אב גד", "אב גד  ", "אב A B גד", "אב 😀 גד", "אב 😀 גד  "}) {
            AttributedString rtl = new AttributedString(text);
            rtl.addAttribute(TextAttribute.FONT, font);
            rtl.addAttribute(TextAttribute.RUN_DIRECTION, TextAttribute.RUN_DIRECTION_RTL);
            TextLayout layout = new TextLayout(rtl.getIterator(), context);
            probe(text, layout, 100);
            probe(text, layout, -12);
        }
        try {
            new TextLayout("abc", font, context).getCaretInfo(TextHitInfo.leading(4));
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        for (String text : new String[]{"漢字A字", "A B C", " A B C", "A B 😀 C", "A B e\u0301 C"}) {
            AttributedString styled = new AttributedString(text);
            styled.addAttribute(TextAttribute.FONT, font);
            styled.addAttribute(TextAttribute.FONT, font.deriveFont(40f), 1, 2);
            TextLayout line = new TextLayout(styled.getIterator(), context);
            probe(text, line, 24);
            probe(text, line, 120);
            probe(text, line, -16);
        }
    }
}
