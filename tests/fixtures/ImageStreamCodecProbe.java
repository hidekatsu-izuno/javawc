import java.awt.image.BufferedImage;
import java.io.*;
import javax.imageio.ImageIO;
import javax.imageio.stream.*;

public class ImageStreamCodecProbe {
    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        BufferedImage image = new BufferedImage(3, 2, BufferedImage.TYPE_INT_RGB);
        image.setRGB(2, 1, 0xff2277aa);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ImageOutputStream sink = ImageIO.createImageOutputStream(bytes)) {
            System.out.println(ImageIO.write(image, "png", sink));
            System.out.println(sink.getStreamPosition() > 8);
        }
        ImageInputStream input = ImageIO.createImageInputStream(new ByteArrayInputStream(bytes.toByteArray()));
        BufferedImage decoded = ImageIO.read(input);
        System.out.println(decoded.getWidth() + "x" + decoded.getHeight());
        System.out.println(decoded.getRGB(2, 1));
        try { input.read(); } catch (IOException expected) { System.out.println("closed"); }
    }
}
