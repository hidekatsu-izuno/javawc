import java.awt.image.BufferedImage;
import java.io.InputStream;
import java.util.Arrays;
import javax.imageio.*;
import javax.imageio.stream.ImageInputStream;

public class ImageSequenceProbe {
    private static void check(String format, boolean forward) throws Exception {
        String codec = format.equals("tagged.jpg") ? "JPEG" : format;
        ImageReader r = ImageIO.getImageReadersByFormatName(codec).next();
        try (InputStream bytes = ImageSequenceProbe.class.getResourceAsStream("/" + format);
             ImageInputStream in = ImageIO.createImageInputStream(bytes)) {
            r.setInput(in, forward);
            System.out.println(format + "/" + forward + "/" + r.getNumImages(false));
            if (forward) {
                try { r.getNumImages(true); throw new AssertionError(); }
                catch (IllegalStateException ok) { System.out.println("no search"); }
            } else {
                System.out.println(r.getNumImages(true) + "/" + r.getNumImages(false));
            }
            for (int i : forward ? new int[]{1, 2} : new int[]{2, 0, 1, 2}) {
                int w = r.getWidth(i), h = r.getHeight(i);
                BufferedImage image = r.read(i);
                if (w != image.getWidth() || h != image.getHeight()) throw new AssertionError();
                System.out.println(i + " " + w + "x" + h + " " + r.getMinIndex() + " "
                        + Arrays.hashCode(image.getRGB(0, 0, w, h, null, 0, w)));
            }
            try { r.read(forward ? 0 : 3); throw new AssertionError(); }
            catch (IndexOutOfBoundsException ok) { System.out.println("index"); }
            r.reset();
            System.out.println(r.getMinIndex() + "/" + r.isSeekForwardOnly());
            try (InputStream fresh = ImageSequenceProbe.class.getResourceAsStream("/" + format);
                 ImageInputStream again = ImageIO.createImageInputStream(fresh)) {
                r.setInput(again);
                System.out.println(r.getMinIndex() + "/" + r.isSeekForwardOnly()
                        + "/" + r.getNumImages(false) + "/" + r.getWidth(0));
            }
        } finally {
            r.dispose();
        }
    }
    public static void main(String[] formats) throws Exception {
        ImageIO.setUseCache(false);
        for (String f : formats) {
            check(f, false);
            check(f, true);
        }
    }
}
