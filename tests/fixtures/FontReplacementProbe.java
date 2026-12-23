import java.awt.*;
import java.awt.font.*;
import java.awt.geom.*;
import java.awt.image.BufferedImage;
import java.text.AttributedString;
import java.util.HashMap;

public class FontReplacementProbe {
    static class Marker extends GraphicAttribute {
        int count;
        Marker(int alignment) { super(alignment); }
        public float getAdvance() { return 13.5f; }
        public float getAscent() { return 19; }
        public float getDescent() { return 4; }
        public void draw(Graphics2D g, float x, float y) {
            count++;
            g.fillRect(Math.round(x), Math.round(y) - 10, 6, 6);
        }
    }
    static void check(boolean result) {
        if (!result) throw new AssertionError();
    }
    static void pixels(TextLayout text, float x, float y) {
        Rectangle r = text.getPixelBounds(null, x, y);
        System.out.println("ink " + r.x + " " + r.y + " " + r.width + " " + r.height);
    }
    static boolean near(double a, double b) { return Math.abs(a - b) < 0.02; }
    public static void main(String[] args) throws Exception {
        Font font = Font.createFont(Font.TRUETYPE_FONT,
            FontReplacementProbe.class.getResourceAsStream("/DejaVuSans.ttf")).deriveFont(12f);
        FontRenderContext frc = new FontRenderContext(null, true, true);
        Marker marker = new Marker(GraphicAttribute.ROMAN_BASELINE);
        AttributedString text = new AttributedString("!A##B!");
        text.addAttribute(TextAttribute.FONT, font);
        text.addAttribute(TextAttribute.CHAR_REPLACEMENT, marker, 2, 4);
        text.addAttribute(TextAttribute.FOREGROUND, Color.RED, 2, 4);
        TextLayout mixed = new TextLayout(text.getIterator(null, 1, 5), frc);
        float a = new TextLayout("A", font, frc).getAdvance();
        float b = new TextLayout("B", font, frc).getAdvance();
        check(near(mixed.getAdvance(), a + 27 + b));
        check(near(mixed.getAscent(), 19) && near(mixed.getDescent(), 4));
        check(near(mixed.getCaretInfo(TextHitInfo.leading(2))[0], a + 13.5));
        TextMeasurer measure = new TextMeasurer(text.getIterator(null, 1, 5), frc);
        check(near(measure.getAdvanceBetween(2, 4), 27));
        check(measure.getLineBreakIndex(1, a + 15) == 3);
        for (int start = 1; start <= 4; start++) {
            System.out.print("graphic break " + start + " ");
            for (float width : new float[]{0, 13.496f, 13.5f, 27f, 100f})
                System.out.print(measure.getLineBreakIndex(start, width) + " ");
            System.out.println();
        }
        check(near(measure.getLayout(2, 4).getAdvance(), 27));
        BufferedImage image = new BufferedImage(100, 60, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = image.createGraphics();
        g.setColor(Color.BLUE);
        mixed.draw(g, 5, 25);
        check(marker.count == 2 && Color.BLUE.equals(g.getColor()));
        check(image.getRGB(15, 17) == Color.RED.getRGB() && image.getRGB(29, 17) == Color.RED.getRGB());
        System.out.println("mixed " + mixed.getCharacterCount() + " " + mixed.getLeading());
        HashMap<TextAttribute, Object> attrs = new HashMap<>();
        attrs.put(TextAttribute.CHAR_REPLACEMENT, new ShapeGraphicAttribute(
                new Rectangle(1, -8, 10, 10), 0, ShapeGraphicAttribute.FILL));
        TextLayout shapes = new TextLayout("xx", attrs, frc);
        System.out.println("shape " + shapes.getAdvance() + " " + shapes.getAscent() + " " + shapes.getDescent());
        Rectangle2D box = shapes.getBounds();
        System.out.println(box.getX() + " " + box.getY() + " " + box.getWidth() + " " + box.getHeight());
        Rectangle2D outline = shapes.getOutline(AffineTransform.getTranslateInstance(2, 4)).getBounds2D();
        System.out.println(outline.getX() + " " + outline.getY() + " " + outline.getWidth() + " " + outline.getHeight());
        HashMap<TextAttribute, Object> crossed = new HashMap<>(attrs);
        crossed.put(TextAttribute.STRIKETHROUGH, TextAttribute.STRIKETHROUGH_ON);
        TextLayout bars = new TextLayout("xx", crossed, frc);
        Shape merged = bars.getOutline(AffineTransform.getTranslateInstance(2, 4));
        PathIterator segments = merged.getPathIterator(null);
        int contours = 0;
        double[] coords = new double[6];
        while (!segments.isDone()) {
            if (segments.currentSegment(coords) == PathIterator.SEG_MOVETO) contours++;
            segments.next();
        }
        System.out.println("crossed graphics " + contours + " " + merged.contains(13.5, 0)
                + " " + merged.contains(6, 0) + " " + merged.contains(13.5, 3));
        shapes.draw(g, 5, 45);
        check(image.getRGB(8, 40) == Color.BLUE.getRGB() && image.getRGB(19, 40) == Color.BLUE.getRGB());
        BufferedImage stamp = new BufferedImage(6, 4, BufferedImage.TYPE_INT_ARGB);
        stamp.setRGB(2, 1, Color.GREEN.getRGB());
        attrs.put(TextAttribute.CHAR_REPLACEMENT, new ImageGraphicAttribute(stamp, 0, 1, 2));
        TextLayout icon = new TextLayout("!", attrs, frc);
        pixels(icon, 0, 0);
        pixels(icon, -2.25f, 3.75f);
        pixels(shapes, 7, 9);
        attrs.put(TextAttribute.CHAR_REPLACEMENT, marker);
        TextLayout marks = new TextLayout("xx", attrs, frc);
        Rectangle first = marks.getPixelBounds(frc, 4, 5);
        first.width = 0;
        int draws = marker.count;
        pixels(marks, 0, 0);
        check(marker.count == draws && marks.getPixelBounds(null, 4, 5).width > 0);
        pixels(marks, -2.25f, 3.75f);
        HashMap<TextAttribute, Object> decorated = new HashMap<>(attrs);
        decorated.put(TextAttribute.UNDERLINE, TextAttribute.UNDERLINE_ON);
        decorated.put(TextAttribute.STRIKETHROUGH, TextAttribute.STRIKETHROUGH_ON);
        pixels(new TextLayout("xx", decorated, frc), 0, 0);
        icon.draw(g, 60, 30);
        System.out.println("image " + icon.getAdvance() + " " + (image.getRGB(61, 29) == Color.GREEN.getRGB()));
        for (int alignment = -2; alignment <= 2; alignment++) {
            attrs.put(TextAttribute.CHAR_REPLACEMENT, new Marker(alignment));
            TextLayout only = new TextLayout("x", attrs, frc);
            float[] offsets = only.getBaselineOffsets();
            System.out.println(only.getBaseline() + " " + offsets[0] + " " + offsets[1] + " " + offsets[2]);
            AttributedString pair = new AttributedString("#A");
            pair.addAttribute(TextAttribute.CHAR_REPLACEMENT, new Marker(alignment), 0, 1);
            pair.addAttribute(TextAttribute.FONT, font, 1, 2);
            TextLayout line = new TextLayout(pair.getIterator(), frc);
            TextLayout isolated = new TextMeasurer(pair.getIterator(), frc).getLayout(0, 1);
            float[] inherited = isolated.getBaselineOffsets();
            System.out.println("isolated " + isolated.getBaseline() + " " + Math.round(inherited[1]*64)
                    + " " + Math.round(inherited[2]*64) + " " + Math.round(isolated.getAscent()*64)
                    + " " + Math.round(isolated.getDescent()*64) + " " + Math.round(isolated.getLeading()*64));
            pair.addAttribute(TextAttribute.UNDERLINE, TextAttribute.UNDERLINE_LOW_TWO_PIXEL, 0, 1);
            Rectangle2D visual = new TextLayout(pair.getIterator(), frc).getBounds();
            System.out.println("visual replacement " + alignment + " " + Math.round(visual.getY() * 64)
                    + " " + Math.round(visual.getHeight() * 64));
            TextHitInfo hit = TextHitInfo.leading(0);
            Point2D point = new Point2D.Float();
            line.hitToPoint(hit, point);
            float[] info = line.getCaretInfo(hit, new Rectangle(0, -50, 100, 100));
            System.out.println(Math.round(info[3] * 10) + " " + Math.round(info[5] * 10) + " " + Math.round(point.getY() * 10));
            System.out.println(Math.round(line.getAscent() * 10) + " " + Math.round(line.getDescent() * 10)
                    + " " + Math.round(line.getBlackBoxBounds(0, 1).getBounds2D().getY() * 10));
        }
        g.dispose();
    }
}
