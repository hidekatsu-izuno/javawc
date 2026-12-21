import java.awt.*;
import java.awt.geom.*;
import java.awt.image.*;

public class GraphicsPaintProbe {
    static class CustomPaint implements Paint {
        boolean disposed;

        public int getTransparency() { return TRANSLUCENT; }

        public PaintContext createContext(ColorModel cm, Rectangle device, Rectangle2D user,
                                          AffineTransform tx, RenderingHints hints) {
            if (tx.getTranslateX() != 2 || hints == null || !device.contains(3, 0))
                throw new AssertionError();
            return new PaintContext() {
                public ColorModel getColorModel() { return ColorModel.getRGBdefault(); }

                public Raster getRaster(int x, int y, int w, int h) {
                    BufferedImage band = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
                    for (int j = 0; j < h; j++)
                        for (int i = 0; i < w; i++)
                            band.setRGB(i, j, 0x80000000 | (x + i) * 0x20000);
                    return band.getRaster();
                }

                public void dispose() { disposed = true; }
            };
        }
    }

    public static void main(String[] args) {
        BufferedImage image = new BufferedImage(14, 6, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = image.createGraphics();
        g.setPaint(Color.YELLOW);
        Paint paint = new LinearGradientPaint(0, 0, 8, 0, new float[]{0, .5f, 1},
                new Color[]{Color.RED, Color.GREEN, Color.BLUE});
        g.setPaint(paint);
        g.setPaint(null);
        g.setColor(null);
        if (g.getColor() != Color.YELLOW || g.getPaint() != paint) throw new AssertionError();
        Graphics2D copy = (Graphics2D)g.create();
        g.setColor(Color.BLACK);
        if (copy.getPaint() != paint || g.getPaint() != Color.BLACK) throw new AssertionError();
        copy.translate(2, 1);
        copy.clipRect(0, 0, 9, 2);
        copy.fill(new Rectangle(-1, 0, 11, 2));
        copy.setBackground(Color.WHITE);
        copy.clearRect(4, 1, 1, 1);
        copy.dispose();
        for (int y = 1; y <= 2; y++)
            for (int x = 1; x <= 11; x++) System.out.println(image.getRGB(x, y));

        BufferedImage tile = new BufferedImage(2, 1, BufferedImage.TYPE_INT_ARGB);
        tile.setRGB(0, 0, Color.CYAN.getRGB());
        tile.setRGB(1, 0, Color.MAGENTA.getRGB());
        g.setPaint(new TexturePaint(tile, new Rectangle(0, 0, 2, 1)));
        g.fillOval(0, 2, 10, 4);
        for (int x = 2; x < 8; x++) System.out.println(image.getRGB(x, 4));
        g.setPaint(new GradientPaint(0, 0, Color.RED, 8, 0, Color.BLUE));
        g.drawLine(0, 5, 9, 5);
        for (int x = 0; x < 10; x++) System.out.println(image.getRGB(x, 5));
        CustomPaint custom = new CustomPaint();
        g.translate(2, 0);
        g.setPaint(custom);
        g.fillRect(0, 0, 4, 1);
        g.dispose();
        if (!custom.disposed) throw new AssertionError();
        for (int x = 2; x < 6; x++) System.out.println(image.getRGB(x, 0));
    }
}
