import java.awt.*;
import java.awt.image.*;
import java.io.ByteArrayOutputStream;
import java.net.URL;
import java.util.Arrays;
import javax.imageio.ImageIO;

public class AwtToolkitProbe {
    static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    static void sample(Toolkit tk, Image image) throws Exception {
        tk.prepareImage(image, -1, -1, null);
        int[] argb = new int[2];
        PixelGrabber grabber = new PixelGrabber(image, 0, 0, 2, 1, argb, 0, 2);
        check(grabber.grabPixels());
        System.out.println(Arrays.toString(argb));
    }

    public static void main(String[] args) throws Exception {
        Toolkit tk = Toolkit.getDefaultToolkit();
        check(tk == Toolkit.getDefaultToolkit());
        System.out.println(Toolkit.getProperty("AWT.enter", "missing"));
        System.out.println(Toolkit.getProperty("missing-key", "fallback"));
        tk.getFontList()[0] = "changed";
        System.out.println(Arrays.toString(tk.getFontList()));
        Font font = new Font("Dialog", Font.PLAIN, 12);
        check(tk.getFontMetrics(font).getFont().equals(font));
        try {
            tk.getColorModel();
            throw new AssertionError();
        } catch (HeadlessException expected) {}
        BufferedImage img = new BufferedImage(2, 1, BufferedImage.TYPE_INT_ARGB);
        img.setRGB(0, 0, 0xffff0000);
        img.setRGB(1, 0, 0xff0000ff);
        System.out.println(tk.checkImage(img, -1, -1, null));
        check(tk.prepareImage(img, -1, -1, null));
        sample(tk, tk.createImage(img.getSource()));
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        check(ImageIO.write(img, "png", output));
        byte[] png = output.toByteArray();
        sample(tk, tk.createImage(png));
        byte[] padded = new byte[png.length + 2];
        System.arraycopy(png, 0, padded, 1, png.length);
        sample(tk, tk.createImage(padded, 1, png.length));
        String path = "nonexistent-toolkit-image.png";
        URL url = new URL("file:/nonexistent-toolkit-image.png");
        check(tk.getImage(path) == tk.getImage(path));
        check(tk.getImage(url) == tk.getImage(url));
        check(tk.createImage(path) != tk.getImage(path));
        check(tk.createImage(url) != tk.getImage(url));
        System.out.println("ok");
    }
}
