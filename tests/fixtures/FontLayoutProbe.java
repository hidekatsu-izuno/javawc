import java.awt.Font;
import java.awt.font.FontRenderContext;
import java.awt.font.TextLayout;
import java.awt.font.TextHitInfo;

public class FontLayoutProbe {
    public static void main(String[] args) throws Exception {
        Font font = Font.createFont(Font.TRUETYPE_FONT,
                FontLayoutProbe.class.getResourceAsStream("/DejaVuSans.ttf")).deriveFont(16f);
        FontRenderContext context = new FontRenderContext(null, true, true);
        for (String text : new String[]{"Hello", "abc אבג", "مرحبا", "אב 123", "a😀b"}) {
            TextLayout layout = new TextLayout(text, font, context);
            System.out.println(layout.getCharacterCount() + ":" + layout.isLeftToRight()
                    + ":" + layout.isVertical() + ":" + Math.round(layout.getAdvance() * 10));
            System.out.println(layout.getAscent() + ":" + layout.getDescent() + ":" + layout.getLeading());
            for (int i = -1; i <= layout.getCharacterCount(); i++) {
                System.out.println(layout.getCharacterLevel(i));
            }
        }
        for (TextHitInfo h : new TextHitInfo[] {TextHitInfo.leading(3), TextHitInfo.trailing(1),
                TextHitInfo.beforeOffset(0), TextHitInfo.afterOffset(8)}) {
            System.out.println(h + ":" + h.getCharIndex() + ":" + h.getInsertionIndex()
                    + ":" + h.hashCode() + ":" + h.isLeadingEdge());
            System.out.println(h.getOtherHit() + ":" + h.getOffsetHit(-2));
            System.out.println(h.equals(h.getOtherHit().getOtherHit()) + ":" + h.equals((Object)h)
                    + ":" + h.equals(null) + ":" + h.equals("not a hit"));
        }
        try {
            new TextLayout("", font, context);
        } catch (IllegalArgumentException expected) {
            System.out.println("empty");
        }
    }
}
