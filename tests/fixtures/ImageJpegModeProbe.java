import java.awt.image.BufferedImage;
import java.io.File;
import java.nio.file.Files;
import javax.imageio.*;
import javax.imageio.plugins.jpeg.JPEGImageWriteParam;
import javax.imageio.stream.ImageOutputStream;

public class ImageJpegModeProbe {
    static void write(File file, boolean progressive, boolean optimize) throws Exception {
        ImageWriter writer = ImageIO.getImageWritersByFormatName("jpeg").next();
        JPEGImageWriteParam param = (JPEGImageWriteParam)writer.getDefaultWriteParam();
        param.setProgressiveMode(progressive ? ImageWriteParam.MODE_DEFAULT : ImageWriteParam.MODE_DISABLED);
        param.setOptimizeHuffmanTables(optimize);
        BufferedImage image = new BufferedImage(93, 67, BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < 67; y++)
            for (int x = 0; x < 93; x++)
                image.setRGB(x, y, (2 * x << 16) | (3 * y << 8) | 128);
        try (ImageOutputStream out = ImageIO.createImageOutputStream(file)) {
            writer.setOutput(out);
            writer.write(null, new IIOImage(image, null, null), param);
        } finally {
            writer.dispose();
        }
    }

    static byte[] check(File file, boolean progressive) throws Exception {
        byte[] data = Files.readAllBytes(file.toPath());
        int frame = 0, scans = 0;
        for (int i = 1; i < data.length; i++) {
            if (data[i-1] != -1) continue;
            int marker = data[i] & 255;
            if (marker == 192 || marker == 194) frame = marker;
            if (marker == 218) scans++;
        }
        if (frame != (progressive ? 194 : 192) || scans < 1 || (progressive && scans < 2))
            throw new AssertionError(frame + "/" + scans);
        BufferedImage decoded = ImageIO.read(file);
        if (decoded.getWidth() != 93 || decoded.getHeight() != 67) throw new AssertionError();
        long error = 0;
        for (int y = 0; y < 67; y++)
            for (int x = 0; x < 93; x++) {
                int rgb = decoded.getRGB(x, y);
                error += Math.abs((rgb >> 16 & 255) - 2 * x)
                       + Math.abs((rgb >> 8 & 255) - 3 * y) + Math.abs((rgb & 255) - 128);
            }
        if (error > 93 * 67 * 3 * 5) throw new AssertionError("color error " + error);
        System.out.println("progressive " + progressive);
        return data;
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        byte[] baseline = null;
        for (int mode = 0; mode < 4; mode++) {
            boolean progressive = mode >= 2;
            File file = new File("mode" + mode + ".jpg");
            if (args.length == 0) write(file, progressive, (mode & 1) != 0);
            byte[] data = check(file, progressive);
            if (mode == 0) baseline = data;
            if (mode == 1 && java.util.Arrays.equals(baseline, data)) throw new AssertionError();
        }
    }
}
