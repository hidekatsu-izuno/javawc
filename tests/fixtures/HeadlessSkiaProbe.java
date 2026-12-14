import java.awt.Color;
import java.awt.Font;
import java.awt.Graphics2D;
import java.awt.font.FontRenderContext;
import java.awt.font.GlyphVector;
import java.awt.image.BufferedImage;

public class HeadlessSkiaProbe {
    static int coverage(BufferedImage image, int left, int top, int right, int bottom) {
        int count = 0;
        for (int y = top; y < bottom; ++y) {
            for (int x = left; x < right; ++x) {
                if ((image.getRGB(x, y) >>> 24) != 0) count++;
            }
        }
        return count;
    }

    public static void main(String[] args) throws Exception {
        BufferedImage image = new BufferedImage(100, 66, BufferedImage.TYPE_INT_ARGB);
        BufferedImage sub = image.getSubimage(2, 2, 96, 62);
        Graphics2D g = sub.createGraphics();
        g.translate(2, 1);
        g.setClip(0, 0, 88, 58);
        g.setColor(new Color(0x808000ff, true));
        g.fillOval(-4, 0, 16, 12);
        System.out.println(Integer.toHexString(image.getRGB(8, 9)));
        System.out.println(Integer.toHexString(image.getRGB(3, 9)));
        System.out.println(Integer.toHexString(image.getRGB(15, 4)));
        g.setColor(Color.RED);
        g.drawOval(20, 0, 10, 10);
        System.out.println(Integer.toHexString(image.getRGB(29, 3)));
        System.out.println(Integer.toHexString(image.getRGB(29, 8)));
        System.out.println(Integer.toHexString(image.getRGB(34, 8)));

        Font f = Font.createFont(0, HeadlessSkiaProbe.class.getResourceAsStream("/DejaVuSans.ttf"))
                .deriveFont(16f);
        g.setFont(f);
        g.setFont(null);
        Graphics2D copy = (Graphics2D)g.create();
        System.out.println(copy.getFont() == f);
        FontRenderContext context = copy.getFontRenderContext();
        System.out.println(context.isAntiAliased() + ":" + context.usesFractionalMetrics());
        copy.drawString("Hello", 0, 30);
        g.drawString("Av", 50f, 30f);
        GlyphVector glyphs = f.createGlyphVector(context, "Hello");
        copy.drawGlyphVector(glyphs, 0f, 50f);
        System.out.println(coverage(image, 0, 16, 50, 35) > 30);
        System.out.println(coverage(image, 54, 16, 88, 35) > 15);
        System.out.println(coverage(image, 0, 36, 50, 55) > 30);
        System.out.println(coverage(image, 0, 0, 4, 66));
        int mismatch = 0;
        for (int y = 16; y < 35; y++) {
            for (int x = 4; x < 50; x++) {
                if (image.getRGB(x, y) != image.getRGB(x, y + 20)) mismatch++;
            }
        }
        System.out.println(mismatch);
        copy.dispose();
        g.dispose();
    }
}
