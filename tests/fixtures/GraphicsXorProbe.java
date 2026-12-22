import java.awt.*;
import java.awt.image.BufferedImage;

public class GraphicsXorProbe {
    public static void main(String[] args) {
        for (int type : new int[]{BufferedImage.TYPE_INT_RGB, BufferedImage.TYPE_INT_ARGB}) {
            BufferedImage dst = new BufferedImage(5, 4, type);
            BufferedImage src = new BufferedImage(2, 1, BufferedImage.TYPE_INT_ARGB);
            src.setRGB(0, 0, 0xff234567);
            src.setRGB(1, 0, 0x00123456);
            Graphics2D g = dst.createGraphics();
            g.setColor(new Color(0x79a010));
            g.fillRect(0, 0, 5, 4);
            g.setColor(new Color(0x123456));
            Graphics paint = g;
            paint.setXORMode(new Color(0x764325));
            Composite xor = g.getComposite();
            if (xor instanceof AlphaComposite) throw new AssertionError();
            try {
                paint.setXORMode(null);
                throw new AssertionError();
            } catch (IllegalArgumentException expected) {
                if (g.getComposite() != xor) throw new AssertionError();
            }
            Graphics copy = g.create();
            g.setPaintMode();
            if (g.getComposite() != AlphaComposite.SrcOver) throw new AssertionError();
            copy.translate(1, 1);
            copy.clipRect(0, 0, 3, 3);
            copy.fillRect(-1, -1, 5, 2);
            copy.fillRect(1, 0, 1, 1);
            copy.drawLine(0, 1, 2, 1);
            copy.drawImage(src, 0, 2, null);
            copy.dispose();
            g.fillRect(0, 0, 1, 1);
            g.setComposite(xor);
            g.fillRect(3, 1, 1, 1);
            g.setBackground(Color.RED);
            g.clearRect(4, 0, 1, 1);
            g.dispose();
            for (int y = 0; y < 4; y++)
                for (int x = 0; x < 5; x++) System.out.println(dst.getRGB(x, y));
            CompositeContext ctx = xor.createContext(src.getColorModel(), dst.getColorModel(), null);
            ctx.compose(src.getRaster(), dst.getRaster(), dst.getRaster());
            ctx.dispose();
            System.out.println(dst.getRGB(0, 0));
            System.out.println(dst.getRGB(1, 0));
        }
    }
}
