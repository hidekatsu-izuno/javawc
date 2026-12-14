import java.awt.Color;
import java.awt.Graphics2D;
import java.awt.image.BufferedImage;

public class GraphicsCurvesProbe {
    static void samples(BufferedImage img, int... coords) {
        for (int i = 0; i < coords.length; i += 2) {
            System.out.println(img.getRGB(coords[i], coords[i + 1]));
        }
    }
    public static void main(String[] args) {
        BufferedImage img = new BufferedImage(40, 40, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = img.createGraphics();
        g.setColor(Color.BLUE);
        g.fillArc(2, 2, 16, 16, 0, 90);
        samples(img, 13, 6, 7, 7, 6, 13, 13, 13);
        g.setColor(Color.RED);
        g.fillArc(2, 2, 16, 16, 0, -90);
        samples(img, 13, 6, 7, 7, 6, 13, 13, 13);
        g.setColor(Color.GREEN);
        g.fillRoundRect(22, 2, 16, 16, 8, 8);
        samples(img, 22, 2, 30, 4, 30, 10, 38, 10);
        g.setColor(Color.WHITE);
        g.drawRoundRect(22, 22, 16, 16, 8, 8);
        samples(img, 22, 22, 30, 22, 30, 30);
        g.drawArc(2, 22, 16, 16, 0, 180);
        samples(img, 10, 22, 10, 30, 10, 38);
        g.dispose();
    }
}
