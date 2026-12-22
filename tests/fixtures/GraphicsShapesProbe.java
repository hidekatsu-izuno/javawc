import java.awt.*;
import java.awt.geom.*;
import java.awt.image.BufferedImage;

public class GraphicsShapesProbe {
    static void check(boolean condition) {
        if (!condition) throw new AssertionError();
    }

    static void hits(Graphics2D g) {
        g.setClip(0, 0, 1, 1);
        g.translate(30, 40);
        g.scale(2, 3);
        Shape rect = new Rectangle(1, 1, 10, 8);
        g.setStroke(new BasicStroke(2));
        check(g.hit(new Rectangle(36, 50, 1, 1), rect, false));
        check(!g.hit(new Rectangle(36, 50, 1, 1), rect, true));
        check(g.hit(new Rectangle(31, 50, 1, 1), rect, true));
        check(!g.hit(new Rectangle(31, 50, 1, 1), rect, false));
        check(!g.hit(new Rectangle(36, 50, 0, 1), rect, false));
        check(!g.hit(new Rectangle(5, 5, 1, 1), rect, false));
        g.setStroke(new BasicStroke(2, BasicStroke.CAP_BUTT, BasicStroke.JOIN_MITER,
                10, new float[]{4, 4}, 0));
        Shape line = new Line2D.Double(0, 4, 20, 4);
        check(g.hit(new Rectangle(33, 50, 1, 1), line, true));
        check(!g.hit(new Rectangle(41, 50, 1, 1), line, true));
        g.setStroke(new Stroke() {
            public Shape createStrokedShape(Shape s) { return new Rectangle(8, 8, 2, 2); }
        });
        check(g.hit(new Rectangle(47, 65, 1, 1), line, true));
        g.rotate(Math.PI / 2);
        check(g.hit(new Rectangle(20, 50, 1, 1), rect, false));
        try {
            g.hit(new Rectangle(), null, false);
            throw new AssertionError();
        } catch (NullPointerException expected) {}
        g.dispose();
    }

    static void pixels(BufferedImage image) {
        int hash = 1;
        for (int y = 0; y < image.getHeight(); y++)
            for (int x = 0; x < image.getWidth(); x++)
                hash = hash * 31 + image.getRGB(x, y);
        System.out.println(hash);
    }

    public static void main(String[] args) {
        BufferedImage image = new BufferedImage(22, 18, BufferedImage.TYPE_INT_ARGB);
        hits(image.createGraphics());
        Graphics2D g = image.createGraphics();
        Graphics base = g;
        Color color = new Color(100, 80, 60);
        g.setColor(color);
        Polygon p = new Polygon(new int[]{2, 9, 9, 2}, new int[]{2, 2, 8, 8}, 4);
        base.fillPolygon(p);
        p.translate(9, 0);
        base.drawPolygon(p);
        for (int y = 0; y < 10; y++) {
            String row = "";
            for (int x = 0; x < 22; x++) row += image.getRGB(x, y) == 0 ? "." : "#";
            System.out.println(row);
        }
        pixels(image);
        try {
            base.drawPolygon(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {}
        g.setStroke(new BasicStroke(4));
        for (boolean raised : new boolean[]{true, false}) {
            for (int size : new int[]{0, 1, 2, 8}) {
                base.draw3DRect(1, 1, size, size, raised);
                g.fill3DRect(11, 5, size, size, raised);
                check(g.getColor() == color);
                pixels(image);
            }
        }
        Paint gradient = new GradientPaint(0, 0, Color.RED, 10, 0, Color.BLUE);
        g.setPaint(gradient);
        g.draw3DRect(0, 0, 20, 16, true);
        check(g.getPaint() == gradient);
        base.fill3DRect(5, 5, 8, 8, false);
        check(g.getPaint() == gradient);
        pixels(image);
        g.dispose();
    }
}
