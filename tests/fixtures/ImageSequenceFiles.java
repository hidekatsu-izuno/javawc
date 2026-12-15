import java.awt.image.BufferedImage;
import java.io.File;
import java.nio.file.Files;
import javax.imageio.*;
import javax.imageio.stream.ImageOutputStream;

// Run only on the reference JDK. All readers receive identical encoded data.
public class ImageSequenceFiles {
    public static void main(String[] args) throws Exception {
        for (String format : new String[]{"GIF", "TIFF", "JPEG"}) {
            File file = new File(args[0], format);
            ImageWriter writer = ImageIO.getImageWritersByFormatName(format).next();
            try (ImageOutputStream output = ImageIO.createImageOutputStream(file)) {
                writer.setOutput(output);
                writer.prepareWriteSequence(null);
                for (int i = 0; i < 3; i++) {
                    BufferedImage image = new BufferedImage(11 - i, 7 + i, BufferedImage.TYPE_INT_RGB);
                    int rgb = format.equals("JPEG") ? i * 0x555555 : 0x124578 ^ (0x212121 * i);
                    for (int y = 0; y < image.getHeight(); y++) {
                        for (int x = 0; x < image.getWidth(); x++) {
                            image.setRGB(x, y, format.equals("JPEG") ? rgb : rgb ^ (x << 16) ^ y);
                        }
                    }
                    writer.writeToSequence(new IIOImage(image, null, null), null);
                }
                writer.endWriteSequence();
            } finally {
                writer.dispose();
            }
            if (format.equals("JPEG")) {
                // A marker-like byte sequence in a comment is not a frame.
                byte[] raw = Files.readAllBytes(file.toPath());
                byte[] comment = {-1, -2, 0, 6, -1, -40, -1, -39};
                byte[] tagged = new byte[raw.length + comment.length];
                System.arraycopy(raw, 0, tagged, 0, 2);
                System.arraycopy(comment, 0, tagged, 2, comment.length);
                System.arraycopy(raw, 2, tagged, 2 + comment.length, raw.length - 2);
                Files.write(new File(args[0], "tagged.jpg").toPath(), tagged);
            }
        }
    }
}
