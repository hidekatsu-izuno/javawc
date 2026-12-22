import java.awt.Font;
import java.awt.Graphics2D;
import java.awt.font.*;
import java.awt.geom.Point2D;
import java.awt.image.BufferedImage;
import java.text.AttributedString;
import java.text.BreakIterator;
import java.util.Collections;

public class FontMeasurerProbe {
    private static void check(boolean value) {
        if (!value) throw new AssertionError();
    }

    public static void main(String[] args) throws Exception {
        Font font = Font.createFont(Font.TRUETYPE_FONT,
                FontMeasurerProbe.class.getResourceAsStream("/DejaVuSans.ttf")).deriveFont(16f);
        FontRenderContext frc = new FontRenderContext(null, true, true);
        AttributedString text = new AttributedString("hello world");
        text.addAttribute(TextAttribute.FONT, font);
        TextLayout layout = new TextLayout(text.getIterator(), frc);
        TextLayout same = new TextLayout("hello world", Collections.singletonMap(TextAttribute.FONT, font), frc);
        // The constructors can produce different internal text runs on OpenJDK.
        check(layout.equals(layout));
        check(layout.getAdvance() == same.getAdvance());
        check(layout.getCharacterCount() == 11);
        TextLayout trailing = new TextLayout("hello ", font, frc);
        TextLayout first = new TextLayout("hello", font, frc);
        check(trailing.getVisibleAdvance() == first.getAdvance());
        TextMeasurer measure = new TextMeasurer(text.getIterator(), frc);
        check(measure.getLayout(0, 5).getAdvance() == first.getAdvance());
        check(measure.getAdvanceBetween(0, 5) == first.getAdvance());
        check(measure.getLineBreakIndex(0, first.getAdvance() + 0.1f) == 5);
        LineBreakMeasurer lines = new LineBreakMeasurer(text.getIterator(), BreakIterator.getLineInstance(), frc);
        check(lines.nextOffset(trailing.getAdvance() + 1f) == 6);
        check(lines.getPosition() == 0);
        check(lines.nextLayout(trailing.getAdvance() + 1f).getCharacterCount() == 6);
        check(lines.nextLayout(1000).getCharacterCount() == 5);
        check(lines.nextLayout(1000) == null);
        lines.setPosition(1);
        check(lines.nextOffset(1000, 4, false) == 4);
        check(lines.nextLayout(0.1f, 5, true) == null);
        TextHitInfo hit = TextHitInfo.leading(1);
        check(layout.getNextLeftHit(hit).getInsertionIndex() == 0);
        check(layout.getNextRightHit(hit).getInsertionIndex() == 2);
        check(layout.getNextRightHit(11) == null);
        check(layout.getVisualOtherHit(hit).equals(TextHitInfo.trailing(0)));
        Point2D point = new Point2D.Float();
        layout.hitToPoint(hit, point);
        check(point.getX() > 0 && point.getY() == 0);
        check(layout.getCaretInfo(hit)[0] == (float)point.getX());
        check(layout.getCaretShape(hit).getBounds2D().getHeight() > 0);
        check(layout.hitTestChar(-1, 0).getInsertionIndex() == 0);
        check(layout.getCaretShapes(1).length == 2);
        check(layout.getCaretShapes(1)[1] == null);
        check(layout.getLogicalHighlightShape(0, 2).getBounds2D().getWidth() > 0);
        check(layout.getVisualHighlightShape(hit, TextHitInfo.leading(3)).getBounds2D().getWidth() > 0);
        int[] selected = layout.getLogicalRangesForVisualSelection(hit, TextHitInfo.leading(3));
        check(selected.length == 2 && selected[0] == 1 && selected[1] == 3);
        check(layout.getOutline(null).getBounds2D().getWidth() > 0);
        check(layout.getBounds().getWidth() > 0);
        check(layout.getBlackBoxBounds(0, 2).getBounds2D().getWidth() > 0);
        check(layout.getPixelBounds(frc, 2, 3).width > 0);
        check(Math.abs(layout.getJustifiedLayout(160f).getAdvance() - 160f) < 0.01f);
        BufferedImage image = new BufferedImage(100, 30, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = image.createGraphics();
        Font original = g.getFont();
        layout.draw(g, 0, 20);
        check(g.getFont() == original);
        g.dispose();
        System.out.println(Math.round(layout.getAdvance() * 10));
    }
}
