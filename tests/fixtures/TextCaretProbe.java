import java.awt.Font;
import java.awt.font.FontRenderContext;
import java.awt.font.TextHitInfo;
import java.awt.font.TextLayout;

public class TextCaretProbe {
    private static void check(String text) {
        Font font = new Font("Dialog", Font.PLAIN, 18);
        TextLayout layout = new TextLayout(text, font, new FontRenderContext(null, true, true));
        float[] offsets = layout.getBaselineOffsets();
        float center = (layout.getDescent() / 2 - layout.getAscent()) / 2;
        System.out.println(layout.getBaseline() + " " + offsets.length + " "
                + (offsets[0] == 0) + " " + (offsets[1] == center)
                + " " + (offsets[2] == -layout.getAscent()));
        offsets[1] = 99;
        if (layout.getBaselineOffsets()[1] != center) throw new AssertionError();

        TextLayout.CaretPolicy policy = TextLayout.DEFAULT_CARET_POLICY;
        TextLayout.CaretPolicy other = new TextLayout.CaretPolicy();
        for (int i = 0; i <= text.length(); i++) {
            TextHitInfo left = TextHitInfo.beforeOffset(i);
            TextHitInfo right = TextHitInfo.afterOffset(i);
            TextHitInfo first = policy.getStrongCaret(left, right, layout);
            TextHitInfo second = other.getStrongCaret(right, left, layout);
            System.out.println(first + " " + second);
            if (policy.getStrongCaret(right, TextHitInfo.leading(i), layout) != right)
                throw new AssertionError();
        }
        try {
            policy.getStrongCaret(TextHitInfo.leading(-2), TextHitInfo.leading(0), layout);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        try {
            policy.getStrongCaret(null, TextHitInfo.leading(0), layout);
            throw new AssertionError();
        } catch (NullPointerException expected) {}
    }

    public static void main(String[] args) {
        check("Hello");
        check("ab אבג cd");
        check("אב 123");
    }
}
