import java.awt.Font;
import java.awt.font.FontRenderContext;
import java.awt.font.LayoutPath;
import java.awt.geom.Point2D;
import java.awt.font.TextLayout;
import java.awt.font.LineMetrics;
import java.text.StringCharacterIterator;
import java.awt.font.TextHitInfo;

public class FontLayoutProbe {
    // Two straight baselines separated by a jump at advance 10.
    private static class SplitPath extends LayoutPath {
        public boolean pointToPath(Point2D point, Point2D location) {
            double x = point.getX();
            boolean before = x <= 10;
            location.setLocation(x, point.getY() - (before ? 0 : 20));
            return before;
        }

        public void pathToPoint(Point2D location, boolean preceding, Point2D point) {
            double x = location.getX();
            boolean before = x < 10 || (x == 10 && preceding);
            point.setLocation(x, location.getY() + (before ? 0 : 20));
        }
    }

    private static void path(LayoutPath path) {
        Point2D point = new Point2D.Double(12, 23);
        Point2D location = new Point2D.Float();
        boolean preceding = path.pointToPath(point, location);
        System.out.println(preceding + ":" + location.getX() + ":" + location.getY());
        path.pathToPoint(location, preceding, point);
        System.out.println(point.getX() + ":" + point.getY());
        location.setLocation(10, 1);
        path.pathToPoint(location, true, point);
        System.out.println(point.getY());
        path.pathToPoint(location, false, point);
        System.out.println(point.getY());
    }

    public static void main(String[] args) throws Exception {
        path(new SplitPath());
        Font font = Font.createFont(Font.TRUETYPE_FONT,
                FontLayoutProbe.class.getResourceAsStream("/DejaVuSans.ttf")).deriveFont(16f);
        FontRenderContext context = new FontRenderContext(null, true, true);
        String sample = "a😀b";
        System.out.println(font.hasUniformLineMetrics());
        LineMetrics line = font.getLineMetrics(sample, context);
        System.out.println(line.getNumChars() + ":" + line.getBaselineIndex());
        System.out.println(line.getHeight() + ":" + line.getAscent() + ":"
                + line.getDescent() + ":" + line.getLeading());
        System.out.println(line.getUnderlineOffset() + ":" + line.getUnderlineThickness()
                + ":" + line.getStrikethroughOffset() + ":" + line.getStrikethroughThickness());
        line.getBaselineOffsets()[0] = 9f;
        for (float offset : line.getBaselineOffsets()) System.out.println(offset);
        System.out.println(font.getLineMetrics(sample, 1, 3, context).getNumChars());
        System.out.println(font.getLineMetrics(sample.toCharArray(), 2, 1, context).getNumChars());
        System.out.println(font.getLineMetrics(new StringCharacterIterator(sample), 0, 3, context).getNumChars());
        for (String text : new String[]{"Hello", "abc אבג", "مرحبا", "אב 123", "a😀b"}) {
            TextLayout layout = new TextLayout(text, font, context);
            System.out.println(layout.getLayoutPath() == null);
            System.out.println(layout.getCharacterCount() + ":" + layout.isLeftToRight()
                    + ":" + layout.isVertical() + ":" + Math.round(layout.getAdvance() * 10));
            System.out.println(layout.getAscent() + ":" + layout.getDescent() + ":" + layout.getLeading());
            TextLayout.CaretPolicy second = new TextLayout.CaretPolicy() {
                public TextHitInfo getStrongCaret(TextHitInfo a, TextHitInfo b, TextLayout line) {
                    return b;
                }
            };
            for (int i = 0; i <= layout.getCharacterCount(); i++) {
                TextHitInfo h = TextHitInfo.afterOffset(i);
                System.out.println(text + " " + i + " " + layout.getNextLeftHit(h) + " "
                        + layout.getNextRightHit(h) + " " + layout.getVisualOtherHit(h));
                System.out.println(layout.getNextLeftHit(i) + " " + layout.getNextRightHit(i));
                System.out.println(layout.getNextLeftHit(i, second) + " " + layout.getNextRightHit(i, second));
            }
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
