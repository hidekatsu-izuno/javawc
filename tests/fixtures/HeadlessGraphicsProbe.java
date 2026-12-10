import java.awt.Color;
import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.image.BufferedImage;

public final class HeadlessGraphicsProbe {
    static String pixel(BufferedImage image, int x, int y) {
        return Integer.toHexString(image.getRGB(x, y));
    }

    public static void main(String[] args) {
        for (int kind = BufferedImage.TYPE_INT_RGB; kind <= BufferedImage.TYPE_BYTE_INDEXED; kind++) {
            BufferedImage image = new BufferedImage(5, 4, kind);
            Graphics2D g = image.createGraphics();
            System.out.println(kind + ":" + g.getClass().getName() + ":" + (g.getColor() == Color.WHITE)
                    + ":" + (g.getBackground() == Color.BLACK) + ":" + (image.getGraphics() instanceof Graphics2D));
            image.setRGB(0, 0, 0x9350ddf4);
            g.setColor(new Color(0x825d3c10, true));
            g.fillRect(-1, -1, 4, 4);
            System.out.println("fill:" + pixel(image, 0, 0) + ":" + pixel(image, 1, 1) + ":" + pixel(image, 4, 3));
            g.setBackground(new Color(0x2a8040aa, true));
            g.clearRect(1, 1, 1, 1);
            g.setColor(null);
            g.dispose();
            g.fillRect(0, 0, 5, 4);
            System.out.println("disposed:" + pixel(image, 0, 0) + ":" + pixel(image, 1, 1) + ":"
                    + Integer.toHexString(g.getColor().getRGB()));

            BufferedImage view = image.getSubimage(3, 1, 2, 2);
            Graphics foreground = view.getGraphics();
            foreground.setColor(Color.RED);
            foreground.translate(1, 0);
            Graphics clone = foreground.create();
            clone.setColor(Color.GREEN);
            clone.fillRect(0, -1, 20, 2);
            clone.dispose();
            foreground.fillRect(-1, 1, 1, 1);
            foreground.fillRect(0, 0, 0, 20);
            foreground.fillRect(Integer.MAX_VALUE, 0, 20, 20);
            foreground.dispose();
            System.out.println("view:" + pixel(image, 4, 1) + ":" + pixel(image, 3, 2) + ":"
                    + pixel(image, 4, 2) + ":" + pixel(image, 4, 3));
        }
    }
}
