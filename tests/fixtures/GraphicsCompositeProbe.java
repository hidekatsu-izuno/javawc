import java.awt.*;
import java.awt.image.BufferedImage;

public class GraphicsCompositeProbe {
    public static void main(String[] args) {
        BufferedImage d = new BufferedImage(8, 6, BufferedImage.TYPE_INT_ARGB);
        BufferedImage s = new BufferedImage(2, 1, BufferedImage.TYPE_INT_ARGB);
        s.setRGB(0, 0, 0x80ff0000);
        s.setRGB(1, 0, 0x00123456);
        Graphics2D g = d.createGraphics();
        if (g.getComposite() != AlphaComposite.SrcOver) throw new AssertionError();
        try {
            g.setComposite(null);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            if (g.getComposite() != AlphaComposite.SrcOver) throw new AssertionError();
        }
        g.setBackground(new Color(0x800000ff, true));
        g.setColor(new Color(0x80ff0000, true));
        for (int rule = 1; rule <= 12; rule++) {
            for (float opacity : new float[]{1, .5f, 0}) {
                Composite op = AlphaComposite.getInstance(rule, opacity);
                g.setComposite(op);
                Graphics2D copy = (Graphics2D)g.create();
                g.setPaintMode();
                if (copy.getComposite() != op || g.getComposite() != AlphaComposite.SrcOver)
                    throw new AssertionError();
                copy.clearRect(0, 0, 8, 6);
                copy.translate(1, 1);
                copy.clipRect(0, 0, 4, 4);
                copy.fillRect(-1, -1, 3, 2);
                copy.drawImage(s, 0, 1, null);
                copy.drawLine(0, 2, 3, 2);
                copy.setPaint(new GradientPaint(0, 0, Color.RED, 4, 0, Color.BLUE));
                copy.fillRect(0, 3, 4, 1);
                copy.dispose();
                System.out.println(rule + " " + opacity);
                for (int y = 0; y < 5; y++)
                    for (int x = 0; x < 3; x++) System.out.println(d.getRGB(x, y));
            }
        }
        g.dispose();
    }
}
