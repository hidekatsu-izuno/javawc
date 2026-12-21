import java.awt.Color;
import java.awt.Graphics2D;
import java.awt.Rectangle;
import java.awt.font.GraphicAttribute;
import java.awt.font.ShapeGraphicAttribute;
import java.awt.geom.AffineTransform;
import java.awt.geom.Rectangle2D;
import java.awt.image.BufferedImage;

public class ShapeGraphicAttributeProbe {
    private static void show(Rectangle2D bounds) {
        System.out.println(bounds.getX() + " " + bounds.getY() + " "
                + bounds.getWidth() + " " + bounds.getHeight());
    }

    private static void check(boolean stroke) {
        Rectangle2D shape = new Rectangle2D.Double(-2.25, -3.5, 7.75, 5);
        ShapeGraphicAttribute attr = new ShapeGraphicAttribute(shape, GraphicAttribute.CENTER_BASELINE, stroke);
        System.out.println(attr.getAlignment() + " " + attr.getAscent() + " " + attr.getDescent()
                + " " + attr.getAdvance() + " " + attr.getJustificationInfo().weight);
        System.out.println((attr.getOutline(null) == shape) + " " + (attr.hashCode() == shape.hashCode()));
        ShapeGraphicAttribute same = new ShapeGraphicAttribute(shape, 1, stroke);
        System.out.println(attr.equals(same) + " " + attr.equals((Object)same) + " "
                + attr.equals(null) + " " + attr.equals(shape) + " "
                + attr.equals(new ShapeGraphicAttribute(shape, 1, !stroke)) + " "
                + attr.equals(new ShapeGraphicAttribute(shape, 0, stroke)));
        attr.getBounds().setRect(0, 0, 1, 1);
        show(attr.getBounds());
        shape.setRect(0, 0, 5, 4);
        show(attr.getBounds());
        show(attr.getOutline(AffineTransform.getTranslateInstance(2, 3)).getBounds2D());

        BufferedImage image = new BufferedImage(14, 13, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = image.createGraphics();
        g.setColor(Color.RED);
        g.translate(2, 1);
        AffineTransform before = g.getTransform();
        attr.draw(g, 2.75f, 3.75f);
        System.out.println(before.equals(g.getTransform()));
        g.dispose();
        System.out.println(image.getRGB(3, 3) + " " + image.getRGB(4, 4)
                + " " + image.getRGB(6, 6) + " " + image.getRGB(11, 10));
    }

    public static void main(String[] args) {
        check(ShapeGraphicAttribute.FILL);
        check(ShapeGraphicAttribute.STROKE);
        GraphicAttribute a = new ShapeGraphicAttribute(new Rectangle(-10, -8, 2, 3), 0, false);
        System.out.println(a.getAscent() + " " + a.getDescent() + " " + a.getAdvance());
        try {
            new ShapeGraphicAttribute(null, 0, true);
            throw new AssertionError();
        } catch (NullPointerException expected) {}
        try {
            new ShapeGraphicAttribute(null, 3, false);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
