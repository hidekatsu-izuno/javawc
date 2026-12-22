import java.awt.image.BufferedImage;
import java.io.File;
import java.nio.file.Files;
import javax.imageio.*;
import javax.imageio.stream.ImageOutputStream;

// Row colors distinguish omitted scan lines from rows read in the wrong order.
public class ImageInterlacedGifProbe {
    static void check(File file, int height, boolean interlaced) throws Exception {
        if (ImageIoGifProbe.interlaced(Files.readAllBytes(file.toPath())) != interlaced)
            throw new AssertionError("descriptor: " + file);
        BufferedImage decoded = ImageIO.read(file);
        if (decoded.getWidth() != 1 || decoded.getHeight() != height)
            throw new AssertionError("dimensions: " + file);
        for (int y = 0; y < height; y++) {
            if ((decoded.getRGB(0, y) & 0xffffff) != y + 1)
                throw new AssertionError(file + " row " + y);
        }
    }

    static void writeExplicit(BufferedImage image, File file, boolean metadata) throws Exception {
        ImageWriter writer = ImageIO.getImageWritersByFormatName("gif").next();
        try (ImageOutputStream out = ImageIO.createImageOutputStream(file)) {
            writer.setOutput(out);
            ImageWriteParam param = writer.getDefaultWriteParam();
            if (!metadata) param.setProgressiveMode(ImageWriteParam.MODE_DEFAULT);
            writer.write(null, new IIOImage(image, null,
                    metadata ? new ImageIoGifProbe.Metadata("4", false, false) : null), param);
        } finally { writer.dispose(); }
    }

    public static void main(String[] args) throws Exception {
        boolean reference = args[0].equals("reference");
        boolean guest = args[0].equals("guest");
        for (int h = 1; h <= 6; h++) {
            File file = new File("rows-" + h + ".gif");
            if (reference || guest) {
                BufferedImage image = new BufferedImage(1, h, BufferedImage.TYPE_INT_RGB);
                for (int y = 0; y < h; y++) image.setRGB(0, y, y + 1);
                if (!ImageIO.write(image, "gif", file)) throw new AssertionError(file);
                if (reference) continue;
                for (boolean metadata : new boolean[]{false, true}) {
                    File explicit = new File("explicit-" + metadata + "-" + h + ".gif");
                    writeExplicit(image, explicit, metadata);
                    check(explicit, h, true);
                }
            }
            check(file, h, args[0].equals("read-reference") || h == 1 || h >= 5);
        }
    }
}
