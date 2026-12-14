import java.awt.*;
import java.awt.font.FontRenderContext;
import java.awt.image.BufferedImage;
import static java.awt.RenderingHints.*;

public class GraphicsHintsProbe {
    static void context(Graphics2D g) {
        FontRenderContext f = g.getFontRenderContext();
        System.out.println(g.getRenderingHints().size());
        System.out.println(g.getRenderingHint(KEY_ANTIALIASING));
        System.out.println(g.getRenderingHint(KEY_INTERPOLATION));
        System.out.println(f.getAntiAliasingHint());
        System.out.println(f.getFractionalMetricsHint());
        System.out.println(f.isAntiAliased() + " " + f.usesFractionalMetrics());
    }

    static int partials(BufferedImage image) {
        int count = 0;
        for (int y = 0; y < image.getHeight(); y++)
            for (int x = 0; x < image.getWidth(); x++) {
                int alpha = image.getRGB(x, y) >>> 24;
                if (alpha > 0 && alpha < 255) count++;
            }
        return count;
    }

    public static void main(String[] args) {
        BufferedImage image = new BufferedImage(36, 32, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = image.createGraphics();
        context(g);
        FontRenderContext first = g.getFontRenderContext();
        g.translate(1, 0);
        System.out.println(g.getFontRenderContext() == first);
        g.translate(-1, 0);
        g.fillOval(2, 2, 12, 14);
        System.out.println(partials(image) == 0);
        g.setRenderingHint(KEY_ANTIALIASING, VALUE_ANTIALIAS_ON);
        g.fillOval(18, 2, 12, 14);
        System.out.println(partials(image) > 0);
        g.setRenderingHint(KEY_FRACTIONALMETRICS, VALUE_FRACTIONALMETRICS_ON);
        context(g);
        RenderingHints copy = g.getRenderingHints();
        copy.clear();
        Graphics2D child = (Graphics2D) g.create();
        RenderingHints map = new RenderingHints(KEY_TEXT_ANTIALIASING, VALUE_TEXT_ANTIALIAS_OFF);
        map.put(KEY_INTERPOLATION, VALUE_INTERPOLATION_BILINEAR);
        child.addRenderingHints(map);
        map.clear();
        context(child);
        BufferedImage src = new BufferedImage(2, 1, BufferedImage.TYPE_INT_RGB);
        src.setRGB(0, 0, 0xff000000);
        src.setRGB(1, 0, 0xffffffff);
        child.drawImage(src, 0, 20, 8, 1, null);
        int mid = image.getRGB(3, 20) & 255;
        System.out.println(mid > 0 && mid < 255);
        for (int x = 0; x < 8; x++) System.out.println(image.getRGB(x, 20) & 255);
        child.setRenderingHint(KEY_INTERPOLATION, VALUE_INTERPOLATION_BICUBIC);
        child.drawImage(src, 0, 21, 8, 1, null);
        for (int x = 0; x < 8; x++) System.out.println(image.getRGB(x, 21) & 255);
        child.dispose();
        context(g);
        g.setRenderingHints(new RenderingHints(KEY_RENDERING, VALUE_RENDER_QUALITY));
        context(g);
        try {
            g.setRenderingHint(KEY_ANTIALIASING, VALUE_INTERPOLATION_BILINEAR);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid value");
        }
        g.dispose();
    }
}
