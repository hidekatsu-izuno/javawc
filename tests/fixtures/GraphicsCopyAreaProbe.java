import java.awt.AlphaComposite;
import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.image.BufferedImage;

public class GraphicsCopyAreaProbe {
    private static BufferedImage image() {
        BufferedImage image = new BufferedImage(9, 7, BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < 7; y++)
            for (int x = 0; x < 9; x++)
                image.setRGB(x, y, 0xff000000 | (y * 9 + x + 1) * 0x030201);
        return image;
    }

    private static void dump(String name, BufferedImage image) {
        int hash = 1;
        for (int y = 0; y < 7; y++)
            for (int x = 0; x < 9; x++)
                hash = hash * 31 + image.getRGB(x, y);
        System.out.println(name + " " + hash);
    }

    public static void main(String[] args) {
        for (int dy = -1; dy <= 1; dy++) {
            for (int dx = -1; dx <= 1; dx++) {
                BufferedImage b = image();
                Graphics g = b.getGraphics();
                g.copyArea(1, 1, 7, 5, dx, dy);
                g.dispose();
                dump("overlap " + dx + " " + dy, b);
            }
        }
        BufferedImage b = image();
        Graphics2D g = b.createGraphics();
        g.copyArea(-2, -1, 7, 4, 3, 2);
        g.copyArea(3, 1, 9, 7, -5, -2);
        dump("edges", b);
        g.translate(1, 2);
        g.setClip(2, 1, 4, 3);
        g.copyArea(-1, -2, 6, 5, 3, 2);
        dump("destination clip", b);
        g.dispose();

        b = image();
        g = b.createGraphics();
        g.translate(0.5, 1.5);
        g.copyArea(0, 0, 4, 3, 1, 1);
        dump("translate", b);
        g.scale(1.5, 1.25);
        g.copyArea(0, 0, 4, 3, 1, 1);
        dump("scale", b);
        g.dispose();

        b = image();
        g = b.createGraphics();
        g.translate(9, 7);
        g.scale(-1, -1);
        try {
            g.copyArea(0, 1, 5, 4, 2, 1);
        } catch (InternalError e) {
            System.out.println(e.getMessage());
        }
        dump("half turn", b);
        g.shear(0.25, 0.5);
        g.copyArea(1, 1, 3, 0, 2, 1);
        g.copyArea(1, 1, -1, 3, 2, 1);
        try {
            g.copyArea(1, 1, 3, 3, 1, 1);
        } catch (InternalError e) {
            System.out.println(e.getMessage());
        }
        g.dispose();

        b = image();
        g = b.createGraphics();
        b.setRGB(0, 0, 0x80000000);
        b.setRGB(1, 0, 0);
        g.copyArea(0, 0, 2, 1, 2, 0);
        dump("source over", b);
        g.setComposite(AlphaComposite.Src);
        g.copyArea(0, 0, 2, 1, 4, 0);
        dump("source", b);
        g.dispose();
    }
}
