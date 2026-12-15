import java.awt.Graphics2D;
import java.awt.Rectangle;
import java.awt.Shape;
import java.awt.geom.AffineTransform;
import java.awt.geom.Rectangle2D;
import java.awt.image.BufferedImage;

public class GraphicsFractionalProbe {
    static void show(Shape s) {
        Rectangle2D r = s.getBounds2D();
        System.out.println(r.getX() + "/" + r.getY() + "/" + r.getWidth() + "/" + r.getHeight());
        Rectangle i = s.getBounds();
        System.out.println(i.x + "/" + i.y + "/" + i.width + "/" + i.height);
    }

    static void center(double offset) {
        BufferedImage image = new BufferedImage(8, 8, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = image.createGraphics();
        g.setClip(new Rectangle2D.Double(1 + offset, 1 + offset, 3, 3));
        g.fillRect(0, 0, 8, 8);
        g.dispose();
        int diagonal = 0;
        for (int i = 0; i < 8; i++) if (image.getRGB(i, i) != 0) diagonal |= 1 << i;
        System.out.println(diagonal);
    }

    public static void main(String[] args) {
        center(0.125);
        center(0.5);
        center(0.625);
        Rectangle2D.Double original = new Rectangle2D.Double(-1.25, 0.5, 3.5, 2.25);
        show(original);
        System.out.println(original.contains(-1.25, 0.5) + "/" + original.contains(2.25, 2.75));
        AffineTransform matrix = new AffineTransform(1, 0.5, -0.5, 1, 4.125, 2.25);
        Shape moved = matrix.createTransformedShape(original);
        original.x = 10.0;
        show(moved);
        Rectangle2D copy = moved.getBounds2D();
        copy.setRect(0, 0, 1, 1);
        show(moved);
        show(matrix.createTransformedShape(moved));
        show(matrix.createTransformedShape(new Rectangle(1, 1, 4, 2)));
        Rectangle2D.Float small = new Rectangle2D.Float();
        small.setRect(1.25, 2.25, 4.5, 3.25);
        show(small);
        System.out.println(small.width + "/" + small.isEmpty());
        BufferedImage image = new BufferedImage(8, 8, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = image.createGraphics();
        g.setClip(small);
        small.width = 0;
        show(g.getClip());
        g.clip(new Rectangle2D.Double(2.25, 1.25, 4.5, 5.5));
        show(g.getClip());
        g.fillRect(0, 0, 8, 8);
        for (int y = 0; y < 8; y++) {
            int bits = 0;
            for (int x = 0; x < 8; x++) if (image.getRGB(x, y) != 0) bits |= 1 << x;
            System.out.println(bits);
        }
        g.dispose();
    }
}
