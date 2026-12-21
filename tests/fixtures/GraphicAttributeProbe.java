import java.awt.Graphics2D;
import java.awt.font.GlyphJustificationInfo;
import java.awt.font.GraphicAttribute;
import java.awt.font.ImageGraphicAttribute;
import java.awt.geom.AffineTransform;
import java.awt.geom.Rectangle2D;
import java.awt.image.BufferedImage;

public class GraphicAttributeProbe {
    private static final class Inline extends GraphicAttribute {
        Inline(int alignment) { super(alignment); }
        public float getAscent() { return 4.5f; }
        public float getDescent() { return 1.5f; }
        public float getAdvance() { return 9; }
        public void draw(Graphics2D g, float x, float y) {}
    }

    private static void show(Rectangle2D box) {
        System.out.println(box.getX() + " " + box.getY() + " " + box.getWidth() + " " + box.getHeight());
    }

    private static void check(GraphicAttribute a) {
        System.out.println(a.getAlignment() + " " + a.getAdvance() + " " + a.getAscent() + " " + a.getDescent());
        show(a.getBounds());
        show(a.getOutline(null).getBounds2D());
        show(a.getOutline(AffineTransform.getTranslateInstance(3, 7)).getBounds2D());
        GlyphJustificationInfo info = a.getJustificationInfo();
        System.out.println(info.weight + " " + info.growPriority + " " + info.growLeftLimit + " "
                + info.growRightLimit + " " + info.shrinkPriority + " " + info.shrinkLeftLimit);
    }

    public static void main(String[] args) {
        check(new Inline(GraphicAttribute.HANGING_BASELINE));
        BufferedImage image = new BufferedImage(7, 4, BufferedImage.TYPE_INT_ARGB);
        check(new ImageGraphicAttribute(image, GraphicAttribute.TOP_ALIGNMENT));
        check(new ImageGraphicAttribute(image, GraphicAttribute.BOTTOM_ALIGNMENT, 9, -3));
        check(new ImageGraphicAttribute(image, GraphicAttribute.ROMAN_BASELINE, -2, 6));
        int align = GraphicAttribute.CENTER_BASELINE;
        ImageGraphicAttribute a = new ImageGraphicAttribute(image, align, 1, 1.5f);
        check(a);
        ImageGraphicAttribute same = new ImageGraphicAttribute(image, align, 1, 1.5f);
        System.out.println(a.equals(same) + " " + a.equals((Object)same) + " " + a.equals(null)
                + " " + a.equals(image) + " " + (a.hashCode() == image.hashCode()));
        System.out.println(a.equals(new ImageGraphicAttribute(image, align))
                + " " + a.equals(new ImageGraphicAttribute(image, 0, 1, 1.5f)));
        image.setRGB(0, 0, 0xff336699);
        BufferedImage out = new BufferedImage(10, 10, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = out.createGraphics();
        a.draw(g, 3.75f, 4.75f);
        g.dispose();
        System.out.println(out.getRGB(2, 3) + " " + out.getRGB(3, 4));
        for (int invalid : new int[]{-3, 3}) {
            try {
                new ImageGraphicAttribute(image, invalid);
                throw new AssertionError();
            } catch (IllegalArgumentException expected) {
                System.out.println(expected.getMessage());
            }
        }
    }
}
