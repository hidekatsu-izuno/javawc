import java.awt.Color;
import java.awt.Graphics2D;
import java.awt.image.BufferedImage;

public class GraphicsPolygonProbe {
    public static void main(String[] args) {
        BufferedImage target = new BufferedImage(24, 24, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = target.createGraphics();
        int[] xs = {0, 12, 12, 0};
        int[] ys = {0, 0, 12, 12};
        g.setColor(Color.GREEN);
        g.translate(3, 3);
        g.setClip(2, 2, 11, 11);
        g.fillPolygon(xs, ys, 4);
        System.out.println(target.getRGB(5, 6));
        System.out.println(target.getRGB(4, 6));
        System.out.println(target.getRGB(15, 6));
        g.setClip(null);
        g.setColor(Color.RED);
        g.drawPolyline(xs, ys, 4);
        System.out.println(target.getRGB(3, 8));
        System.out.println(target.getRGB(8, 3));
        g.drawPolygon(xs, ys, 4);
        System.out.println(target.getRGB(3, 8));
        System.out.println(target.getRGB(15, 8));
        System.out.println(target.getRGB(8, 15));
        g.dispose();
    }
}
