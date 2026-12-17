// Reference-only reproducer. Print observations so fixes in later JDKs are visible.
import java.awt.Point;
import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import javax.imageio.*;
import javax.imageio.stream.ImageInputStream;

public class OpenJdkImageIssues {
    static BufferedImage read(BufferedImage src, String format, BufferedImage dest, int first)
            throws Exception {
        ByteArrayOutputStream data = new ByteArrayOutputStream();
        if (!ImageIO.write(src, format, data)) throw new AssertionError(format);
        ImageReader reader = ImageIO.getImageReadersByFormatName(format).next();
        try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(data.toByteArray()))) {
            reader.setInput(in);
            ImageReadParam p = reader.getDefaultReadParam();
            if (dest != null) p.setDestination(dest);
            if (first >= 0) p.setSourceProgressivePasses(first, 1);
            else if (dest != null) p.setDestinationOffset(new Point(1, 0));
            return reader.read(0, p);
        } finally { reader.dispose(); }
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        for (int h = 1; h <= 6; h++) {
            BufferedImage src = new BufferedImage(1, h, BufferedImage.TYPE_INT_RGB);
            for (int y = 0; y < h; y++) src.setRGB(0, y, y + 1);
            BufferedImage result = read(src, "gif", null, -1);
            System.out.print("GIF height " + h + " ");
            for (int y = 0; y < h; y++) System.out.print(result.getRGB(0, y) & 255);
            System.out.println();
        }
        BufferedImage rows = new BufferedImage(1, 16, BufferedImage.TYPE_BYTE_INDEXED);
        for (int y = 0; y < 16; y++) rows.getRaster().setSample(0, y, 0, y + 1);
        for (int first = 0; first < 4; first++) {
            BufferedImage dest = new BufferedImage(1, 16, BufferedImage.TYPE_BYTE_INDEXED);
            for (int y = 0; y < 16; y++) dest.getRaster().setSample(0, y, 0, 203);
            read(rows, "gif", dest, first);
            int changed = 0;
            for (int y = 0; y < 16; y++)
                if (dest.getRaster().getSample(0, y, 0) != 203) changed++;
            System.out.println("GIF pass " + first + " changed " + changed);
        }
        BufferedImage src = new BufferedImage(3, 1, BufferedImage.TYPE_BYTE_BINARY);
        BufferedImage dest = new BufferedImage(5, 1, BufferedImage.TYPE_BYTE_BINARY);
        for (int x = 0; x < 5; x++) dest.getRaster().setSample(x, 0, 0, 1);
        read(src, "bmp", dest, -1);
        System.out.print("BMP offset ");
        for (int x = 0; x < 5; x++) System.out.print(dest.getRaster().getSample(x, 0, 0));
        System.out.println();
    }
}
