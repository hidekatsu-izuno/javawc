import java.awt.*;
import java.awt.geom.AffineTransform;
import java.awt.image.BufferedImage;

public class GraphicsTransformProbe {
    static void matrix(AffineTransform t) {
        double[] values = new double[6];
        t.getMatrix(values);
        for (double x : values) System.out.print((int)(x * 4) + " ");
        System.out.println();
    }

    static void pixels(BufferedImage image) {
        for (int y = 0; y < image.getHeight(); y++) {
            for (int x = 0; x < image.getWidth(); x++) {
                int p = image.getRGB(x, y);
                System.out.print(p == 0 ? "." : p == -1 ? "W" : p == 0xffff0000 ? "R" :
                                 p == 0xff0000ff ? "B" : "?");
            }
            System.out.println();
        }
    }

    public static void main(String[] args) {
        BufferedImage image = new BufferedImage(16, 12, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = image.createGraphics();
        AffineTransform initial = g.getTransform();
        g.translate(2, 1);
        g.scale(2, 3);
        matrix(g.getTransform());
        matrix(g.getFontRenderContext().getTransform());
        g.setClip(1, 1, 4, 2);
        Rectangle clip = g.getClipBounds();
        System.out.println(clip.x + " " + clip.y + " " + clip.width + " " + clip.height);
        g.fillRect(-1, 0, 20, 10);
        Graphics2D child = (Graphics2D)g.create();
        child.translate(1, 1);
        child.setBackground(Color.BLUE);
        child.clearRect(1, 0, 2, 1);
        child.dispose();
        matrix(g.getTransform());
        g.setTransform(initial);
        clip = g.getClipBounds();
        System.out.println(clip.x + " " + clip.y + " " + clip.width + " " + clip.height);
        g.setClip(null);
        pixels(image);
        AffineTransform turn = AffineTransform.getTranslateInstance(14, 2);
        turn.quadrantRotate(1);
        g.setTransform(turn);
        turn.setToIdentity();
        g.getTransform().scale(2, 4);
        matrix(g.getTransform());
        g.setColor(Color.RED);
        g.fillRect(1, 1, 4, 3);
        g.fillPolygon(new int[]{0, 2, 2, 0}, new int[]{6, 6, 9, 9}, 4);
        BufferedImage src = new BufferedImage(2, 2, BufferedImage.TYPE_INT_ARGB);
        src.setRGB(0, 0, 0xffff0000);
        src.setRGB(1, 0, 0xff0000ff);
        src.setRGB(0, 1, -1);
        src.setRGB(1, 1, 0xffff0000);
        System.out.println(g.drawImage(src, 4, 8, 4, 4, null));
        pixels(image);
        g.setTransform(initial);
        g.rotate(Math.PI / 2, 2, 3);
        g.shear(0.5, -0.5);
        g.translate(0.25, 0.75);
        g.transform(AffineTransform.getScaleInstance(-1, 2));
        matrix(g.getTransform());
        matrix(g.getFontRenderContext().getTransform());
        g.rotate(Math.PI);
        matrix(g.getTransform());
        g.dispose();
    }
}
