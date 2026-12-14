import java.awt.*;
import java.awt.image.BufferedImage;
import java.awt.geom.AffineTransform;

public class GraphicsClipTransformProbe {
    static void bounds(Graphics2D g) {
        Rectangle b = g.getClipBounds();
        System.out.println(b.x + " " + b.y + " " + b.width + " " + b.height);
    }
    static void show(BufferedImage image) {
        for (int y = 0; y < image.getHeight(); y++) {
            for (int x = 0; x < image.getWidth(); x++) {
                int p = image.getRGB(x, y);
                System.out.print(p == 0 ? "." : p == -1 ? "W" : p == 0xffff0000 ? "R" : "B");
            }
            System.out.println();
        }
    }
    @SuppressWarnings("deprecation")
    static void hits(Graphics g) {
        Rectangle r = g.getClipRect();
        System.out.println(r == null || (r.x == g.getClipBounds().x && r.width == g.getClipBounds().width));
        System.out.println(g.hitClip(-40, -40, 10, 10));
        System.out.println(g.hitClip(0, 0, 0, 1));
        System.out.println(g.hitClip(1, 1, -1, 1));
        System.out.println(g.hitClip(3, 3, 3, 3));
        System.out.println(g.hitClip(15, 12, 1, 1));
    }

    public static void main(String[] args) {
        BufferedImage image = new BufferedImage(15, 12, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = image.createGraphics();
        AffineTransform identity = g.getTransform();
        hits(g);
        g.translate(6, 1);
        g.transform(new AffineTransform(1, 1, -1, 1, 0, 0));
        g.setClip(0, 0, 6, 5);
        hits(g);
        bounds(g);
        g.setTransform(identity);
        bounds(g);
        Shape saved = g.getClip();
        System.out.println(saved.contains(6.5, 3.5) + " " + saved.contains(1.5, 2.5));
        g.setClip(null);
        g.setClip(saved);
        g.fillRect(0, 0, 15, 12);
        show(image);
        Graphics2D child = (Graphics2D) g.create();
        child.setColor(Color.RED);
        child.clipRect(4, 2, 6, 7);
        hits(child);
        bounds(child);
        child.drawLine(0, 2, 14, 2);
        child.fillRect(0, 3, 15, 10);
        child.dispose();
        show(image);
        g.setClip(null);
        g.setBackground(new Color(0, true));
        g.clearRect(0, 0, 15, 12);
        g.shear(0.5, 0);
        g.setClip(new Rectangle(1, 1, 6, 8));
        bounds(g);
        g.setTransform(identity);
        bounds(g);
        BufferedImage src = new BufferedImage(1, 1, BufferedImage.TYPE_INT_ARGB);
        src.setRGB(0, 0, 0xff0000ff);
        g.drawImage(src, 0, 0, 15, 12, null);
        show(image);
        g.rotate(Math.PI / 4, 7, 6);
        g.clipRect(3, 2, 7, 7);
        g.setTransform(identity);
        g.setColor(Color.RED);
        g.fillRect(0, 0, 15, 12);
        show(image);
        g.setClip(null);
        g.clearRect(0, 0, 15, 12);
        AffineTransform warp = new AffineTransform(1, 1, -1, 1, 6, 1);
        Shape diamond = warp.createTransformedShape(new Rectangle(0, 0, 6, 5));
        warp.setToIdentity();
        System.out.println(diamond.contains(6.5, 3.5) + " " + diamond.contains(1.5, 2.5));
        g.clip(diamond);
        g.clip(new Rectangle(1, 1, 11, 11));
        g.fill(new Rectangle(0, 0, 15, 12));
        show(image);
        g.setClip(null);
        g.clearRect(0, 0, 15, 12);
        Shape box = AffineTransform.getScaleInstance(2, 3)
                .createTransformedShape(new Rectangle(1, 1, 5, 2));
        g.fill(box);
        g.setColor(Color.BLUE);
        g.draw(new Rectangle(2, 3, 9, 5));
        show(image);
        g.dispose();
    }
}
