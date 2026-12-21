import java.awt.*;
import java.awt.geom.*;
import java.awt.image.*;

public class AwtPaintProbe {
    static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    static void sample(Paint paint, AffineTransform tx) {
        RenderingHints hints = new RenderingHints(RenderingHints.KEY_INTERPOLATION,
                RenderingHints.VALUE_INTERPOLATION_NEAREST_NEIGHBOR);
        Rectangle r = new Rectangle(-3, -1, 14, 3);
        PaintContext context = paint.createContext(ColorModel.getRGBdefault(), r, r, tx, hints);
        tx.setToIdentity();
        Raster tile = context.getRaster(r.x, r.y, r.width, r.height);
        System.out.println(paint.getTransparency());
        for (int y = 0; y < r.height; y++) {
            for (int x = 0; x < r.width; x++) {
                System.out.println(context.getColorModel().getRGB(tile.getDataElements(x, y, null)));
            }
        }
        context.dispose();
    }

    public static void main(String[] args) {
        Point2D a = new Point2D.Double(0, 0);
        Point2D b = new Point2D.Double(4, 0);
        Color end = new Color(17, 35, 128, 97);
        GradientPaint gradient = new GradientPaint(a, Color.RED, b, end, true);
        a.setLocation(-5, -5);
        gradient.getPoint2().setLocation(-1, -1);
        check(gradient.getPoint1().getX() == 0 && gradient.getPoint2().getX() == 4);
        check(gradient.getColor1() == Color.RED && gradient.getColor2() == end && gradient.isCyclic());
        sample(gradient, AffineTransform.getTranslateInstance(1, 0));
        sample(new GradientPaint(0, 0, Color.BLUE, 4, 0, Color.WHITE),
                AffineTransform.getScaleInstance(2, 1));
        sample(new GradientPaint(0, 0, Color.BLUE, 0, 4, Color.WHITE, true), new AffineTransform());
        sample(new GradientPaint(b, end, b, Color.WHITE), new AffineTransform());
        try {
            new GradientPaint(1, 1, null, 2, 2, end);
            throw new AssertionError();
        } catch (NullPointerException expected) {}

        BufferedImage img = new BufferedImage(2, 2, BufferedImage.TYPE_INT_ARGB);
        img.setRGB(0, 0, 0xff123456);
        img.setRGB(1, 0, 0xfffedcba);
        img.setRGB(0, 1, 0xff345678);
        Rectangle2D rect = new Rectangle2D.Double(1, 0, 4, 2);
        TexturePaint tex = new TexturePaint(img, rect);
        rect.setRect(0, 0, 1, 1);
        tex.getAnchorRect().setRect(0, 0, 2, 2);
        check(tex.getImage() == img && tex.getAnchorRect().getWidth() == 4);
        sample(tex, AffineTransform.getTranslateInstance(2, 0));
    }
}
