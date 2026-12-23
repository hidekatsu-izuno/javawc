import java.awt.Font;
import java.awt.Graphics2D;
import java.awt.font.*;
import java.awt.geom.Point2D;
import java.awt.image.BufferedImage;
import java.text.AttributedString;
import java.text.BreakIterator;
import java.text.CharacterIterator;
import java.text.AttributedCharacterIterator;
import java.util.Collections;

public class FontMeasurerProbe {
    private static void check(boolean value) {
        if (!value) throw new AssertionError();
    }

    static class Boundaries extends BreakIterator {
        CharacterIterator source;
        public void setText(String text) { throw new AssertionError("lost source offsets"); }
        public void setText(CharacterIterator text) {
            System.out.println("reset " + (source == text) + " " + text.getBeginIndex() + " "
                    + text.getIndex() + " " + text.getEndIndex() + " " + text.first() + text.last());
            source = text;
            first();
        }
        public CharacterIterator getText() { return source; }
        public int current() { return source.getIndex(); }
        public int first() { source.first(); return current(); }
        public int last() {
            System.out.println("last");
            source.setIndex(source.getEndIndex());
            return current();
        }
        public int following(int offset) {
            System.out.println("following " + offset + " " + (int)source.setIndex(offset));
            return next();
        }
        public int preceding(int offset) {
            System.out.println("preceding " + offset);
            source.setIndex(offset);
            return previous();
        }
        public int previous() {
            System.out.println("previous " + current());
            return source.previous() == CharacterIterator.DONE ? DONE : current();
        }
        public int next() {
            if (current() == source.getEndIndex()) return DONE;
            source.next();
            return current();
        }
        public int next(int count) {
            while (count > 0) { next(); count--; }
            while (count < 0) { previous(); count++; }
            return current();
        }
    }

    static AttributedCharacterIterator part(String text, Font font) {
        AttributedString styled = new AttributedString("xx" + text + "yy");
        styled.addAttribute(TextAttribute.FONT, font);
        return styled.getIterator(null, 2, text.length() + 2);
    }

    static void boundaries(Font font, FontRenderContext frc) {
        float ab = new TextLayout("ab", font, frc).getAdvance() + .1f;
        float a = new TextLayout("a", font, frc).getAdvance() + .1f;
        for (BreakIterator breaks : new BreakIterator[]{new Boundaries(),
                BreakIterator.getLineInstance(), BreakIterator.getCharacterInstance()}) {
            LineBreakMeasurer lines = new LineBreakMeasurer(part("ab   cd", font), breaks, frc);
            CharacterIterator source = breaks.getText();
            CharacterIterator clone = (CharacterIterator)source.clone();
            System.out.println("range " + source.getBeginIndex() + " " + source.getEndIndex()
                    + " " + clone.setIndex(7) + " " + lines.getPosition());
            System.out.println("word " + lines.nextOffset(a, 9, true) + " " + lines.nextOffset(a));
            System.out.println("spaces " + lines.nextOffset(ab) + " " + lines.nextOffset(ab, 5, true));
            System.out.println("count " + lines.nextLayout(ab).getCharacterCount() + " " + lines.getPosition());
            lines.setPosition(7);
            float c = new TextLayout("c", font, frc).getAdvance() + .1f;
            System.out.println("end " + lines.nextOffset(c) + " " + lines.nextOffset(c, 9, true));
            lines.setPosition(9);
            System.out.println("done " + lines.nextOffset(10, 6, true) + " " + (lines.nextLayout(10, 6, true) == null));
            lines.insertChar(part("ab!   cd", font), 4);
            System.out.println("insert " + lines.getPosition() + " " + lines.nextLayout(999).getCharacterCount());
            lines.deleteChar(part("ab   cd", font), 4);
            System.out.println("delete " + lines.getPosition() + " " + lines.nextOffset(ab));
            try { lines.setPosition(1); throw new AssertionError(); }
            catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
            try { lines.nextOffset(a, 2, false); throw new AssertionError(); }
            catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        }
        try { new LineBreakMeasurer(part("", font), frc); throw new AssertionError(); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
    }

    static void paragraphMetrics(Font font, FontRenderContext frc) {
        Font large = font.deriveFont(32f);
        Font high = large.deriveFont(Collections.singletonMap(
                TextAttribute.SUPERSCRIPT, TextAttribute.SUPERSCRIPT_SUPER));
        Font low = large.deriveFont(Collections.singletonMap(
                TextAttribute.SUPERSCRIPT, TextAttribute.SUPERSCRIPT_SUB));
        Font turn = large.deriveFont(java.awt.geom.AffineTransform.getQuadrantRotateInstance(1));
        for (Font first : new Font[]{large, high, low, turn}) {
            for (float ratio : new float[]{0f, .5f, 1f}) {
                AttributedString p = new AttributedString("!XX a b c  !");
                p.addAttribute(TextAttribute.FONT, first, 1, 4);
                p.addAttribute(TextAttribute.FONT, font, 4, 11);
                p.addAttribute(TextAttribute.JUSTIFICATION, ratio, 1, 4);
                TextMeasurer m = new TextMeasurer(p.getIterator(null, 1, 11), frc);
                LineBreakMeasurer wrap = new LineBreakMeasurer(p.getIterator(null, 1, 11), frc);
                wrap.setPosition(4);
                for (TextLayout line : new TextLayout[]{m.getLayout(1, 11), m.getLayout(4, 11),
                        wrap.nextLayout(1000), new TextLayout("XX ", first, frc)}) {
                    TextLayout wide = line.getJustifiedLayout(line.getVisibleAdvance() + 40);
                    float[] offsets = wide.getBaselineOffsets();
                    System.out.println("metrics " + wide.getBaseline() + " " + Math.round(offsets[1]*64)
                            + " " + Math.round(offsets[2]*64) + " " + Math.round(wide.getAscent()*64)
                            + " " + Math.round(wide.getDescent()*64) + " " + Math.round(wide.getLeading()*64)
                            + " " + Math.round((wide.getAdvance()-line.getAdvance())*64));
                }
            }
        }
    }

    static void breakWidths(Font font, FontRenderContext frc) {
        for (float tracking : new float[]{0f, .125f, -.125f}) {
            Font spaced = font.deriveFont(Collections.singletonMap(TextAttribute.TRACKING, tracking));
            Font ligatures = spaced.deriveFont(Collections.singletonMap(TextAttribute.LIGATURES,
                    TextAttribute.LIGATURES_ON));
            for (String value : new String[]{"aaaaa", "a\u0301bc", "office", "אבגד", "AאבB"}) {
                AttributedString text = new AttributedString("!" + value + "!");
                text.addAttribute(TextAttribute.FONT, ligatures);
                TextMeasurer m = new TextMeasurer(text.getIterator(null, 1, value.length() + 1), frc);
                System.out.print("break " + value + " " + tracking + " ");
                for (int start = 1; start <= 2; start++) {
                    for (int width = 0; width <= 65; width++)
                        System.out.print(m.getLineBreakIndex(start, width));
                    System.out.print(" ");
                }
                System.out.println();
            }
        }
        for (Font variant : new Font[]{font.deriveFont(16.375f),
                font.deriveFont(Collections.singletonMap(TextAttribute.WIDTH, 1.5f))}) {
            Font tracked = variant.deriveFont(Collections.singletonMap(TextAttribute.TRACKING, .5f));
            TextMeasurer measured = new TextMeasurer(part("aaaa", tracked), frc);
            float glyph = new TextLayout("a", variant, frc).getAdvance();
            float width = 2 * glyph + .5f * variant.getSize();
            System.out.println("tracking " + measured.getLineBreakIndex(2, width - .02f)
                    + " " + measured.getLineBreakIndex(2, width + .02f));
        }
        AttributedString p = new AttributedString("aaabbb");
        p.addAttribute(TextAttribute.FONT, font);
        p.addAttribute(TextAttribute.FOREGROUND, java.awt.Color.RED, 0, 3);
        TextMeasurer m = new TextMeasurer(p.getIterator(), frc);
        for (int length = 1; length <= 6; length++) {
            float width = m.getAdvanceBetween(0, length);
            System.out.println("epsilon " + length + " " + m.getLineBreakIndex(0, width - .006f)
                    + " " + m.getLineBreakIndex(0, width - .004f)
                    + " " + m.getLineBreakIndex(0, width));
        }
    }

    public static void main(String[] args) throws Exception {
        Font font = Font.createFont(Font.TRUETYPE_FONT,
                FontMeasurerProbe.class.getResourceAsStream("/DejaVuSans.ttf")).deriveFont(16f);
        FontRenderContext frc = new FontRenderContext(null, true, true);
        breakWidths(font, frc);
        boundaries(font, frc);
        paragraphMetrics(font, frc);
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
