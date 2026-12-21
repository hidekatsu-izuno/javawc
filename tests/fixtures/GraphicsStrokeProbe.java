import java.awt.*;
import java.awt.geom.*;
import java.awt.image.BufferedImage;

public class GraphicsStrokeProbe {
    static class Marker implements Stroke {
        public Shape createStrokedShape(Shape s) {
            Rectangle r = s.getBounds();
            return new Rectangle(r.x, r.y, 2, 2);
        }
    }

    public static void main(String[] args) {
        BufferedImage image = new BufferedImage(40, 50, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = image.createGraphics();
        Stroke original = g.getStroke();
        if (!original.equals(new BasicStroke())) throw new AssertionError();
        try {
            g.setStroke(null);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            if (g.getStroke() != original) throw new AssertionError();
        }
        Stroke thick = new BasicStroke(4, BasicStroke.CAP_BUTT, BasicStroke.JOIN_MITER);
        g.setStroke(thick);
        Graphics2D copy = (Graphics2D)g.create();
        g.setStroke(original);
        if (copy.getStroke() != thick || g.getStroke() != original) throw new AssertionError();
        copy.translate(2, 1);
        copy.setClip(1, 0, 32, 49);
        copy.setColor(Color.RED);
        copy.drawLine(0, 3, 28, 3);
        copy.drawRect(4, 10, 14, 10);
        copy.setStroke(new BasicStroke(4, BasicStroke.CAP_BUTT, BasicStroke.JOIN_BEVEL,
                10, new float[]{4, 4}, 0));
        copy.draw(new Line2D.Double(2, 26, 34, 26));
        copy.setStroke(thick);
        copy.drawPolyline(new int[]{4, 12, 12}, new int[]{32, 32, 38}, 3);
        copy.drawPolygon(new int[]{20, 28, 28, 20}, new int[]{32, 32, 38, 38}, 4);
        copy.dispose();
        for (int y = 0; y < 42; y++) {
            String row = "";
            for (int x = 0; x < 40; x++) row += image.getRGB(x, y) == 0 ? "." : "#";
            System.out.println(row);
        }
        g.setStroke(new Marker());
        g.drawLine(1, 42, 10, 42);
        g.drawOval(11, 42, 6, 6);
        g.drawRoundRect(21, 42, 6, 6, 2, 2);
        g.drawArc(31, 42, 6, 6, 0, 360);
        for (int x = 1; x < 40; x += 10) {
            System.out.println(image.getRGB(x, 42));
            System.out.println(image.getRGB(x + 2, 42));
        }
        BufferedImage scaled = new BufferedImage(20, 20, BufferedImage.TYPE_INT_ARGB);
        Graphics2D transformed = scaled.createGraphics();
        transformed.scale(2, 2);
        transformed.setStroke(thick);
        transformed.setPaint(new GradientPaint(0, 0, Color.RED, 8, 0, Color.BLUE));
        transformed.drawLine(1, 4, 9, 4);
        transformed.dispose();
        for (int y = 3; y <= 12; y++) System.out.println(scaled.getRGB(8, y));
        g.dispose();
    }
}
