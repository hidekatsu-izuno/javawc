import java.awt.*;
import java.awt.image.*;

public class ImagePriorityProbe {
    static final class Custom extends Image {
        int marker = 77;
        public int getWidth(ImageObserver observer) { return 3; }
        public int getHeight(ImageObserver observer) { return 2; }
        public ImageProducer getSource() { return null; }
        public Graphics getGraphics() { return null; }
        public Object getProperty(String name, ImageObserver observer) { return UndefinedProperty; }
        float priority() { return accelerationPriority; }
        void priority(float value) { accelerationPriority = value; }
    }

    static void probe(Image image) {
        System.out.println(image.getAccelerationPriority());
        for (float value : new float[]{0, .25f, 1, Float.NaN, -1, 1.01f, .75f}) {
            try {
                image.setAccelerationPriority(value);
            } catch (IllegalArgumentException e) {
                System.out.println(e.getMessage());
            }
            System.out.println(image.getAccelerationPriority());
        }
    }

    public static void main(String[] args) {
        Custom custom = new Custom();
        probe(custom);
        System.out.println(custom.priority());
        custom.priority(.125f);
        System.out.println(custom.getAccelerationPriority());
        System.out.println(custom.marker);
        BufferedImage b = new BufferedImage(3, 2, BufferedImage.TYPE_INT_ARGB);
        b.setRGB(1, 0, Color.GREEN.getRGB());
        probe(b);
        BufferedImage sub = b.getSubimage(1, 0, 1, 1);
        probe(sub);
        System.out.println(sub.getRGB(0, 0));
        probe(b.getScaledInstance(6, 4, Image.SCALE_FAST));
        BaseMultiResolutionImage multi = new BaseMultiResolutionImage(sub, b);
        probe(multi);
        System.out.println(multi.getWidth(null));
        Graphics2D g = b.createGraphics();
        VolatileImage volatileImage = g.getDeviceConfiguration().createCompatibleVolatileImage(4, 3);
        probe(volatileImage);
        System.out.println(volatileImage.getTransparency());
        System.out.println(volatileImage.getSnapshot().getWidth());
        g.dispose();
    }
}
