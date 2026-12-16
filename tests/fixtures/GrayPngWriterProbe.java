import java.awt.Rectangle;
import java.awt.image.BufferedImage;
import java.io.*;
import java.nio.file.Files;
import javax.imageio.*;
import javax.imageio.stream.ImageOutputStream;

// Cross-read files with OpenJDK, including non-byte-aligned rows, source
// subregions, translated views and chunks that cross a 4096-sample boundary.
public class GrayPngWriterProbe {
    static BufferedImage source(int depth) throws IOException {
        if (depth == 2 || depth == 4) {
            String encoded = depth == 2 ?
                "iVBORw0KGgoAAAANSUhEUgAAABEAAAACAgAAAADR9HCyAAAAD0lEQVR4nGOQBoIGBjAJAAmIAdmjj5zHAAAAAElFTkSuQmCC" :
                "iVBORw0KGgoAAAANSUhEUgAAABEAAAACBAAAAABetIUSAAAAFUlEQVR4nGNgVHZN71x99n0BA5wFAEjsCGEzYOc4AAAAAElFTkSuQmCC";
            return ImageIO.read(new ByteArrayInputStream(java.util.Base64.getDecoder().decode(encoded)));
        }
        return new BufferedImage(4121, 4, depth == 1 ? 12 : depth == 8 ? 10 : 11);
    }

    static void test(int depth, boolean indexed, boolean sample, boolean interlaced, boolean check) throws Exception {
        BufferedImage src = indexed ? new BufferedImage(4121, 4, BufferedImage.TYPE_BYTE_INDEXED) : source(depth);
        int mask = (1 << depth) - 1;
        for (int y = 0; y < src.getHeight(); y++)
            for (int x = 0; x < src.getWidth(); x++)
                src.getRaster().setSample(x, y, 0, (x * 251 + y * 127) & mask);
        BufferedImage view = src.getSubimage(1, 0, src.getWidth() - 2, src.getHeight());
        File file = new File((indexed ? "indexed" : "gray") + depth + (sample ? "-sample" : "") + (interlaced ? "-adam7" : "") + ".png");
        if (!check && !sample) {
            if (!ImageIO.write(view, "PNG", file)) throw new AssertionError();
        } else if (!check) {
            ImageWriter writer = ImageIO.getImageWritersByFormatName("png").next();
            ImageWriteParam p = writer.getDefaultWriteParam();
            if (interlaced) p.setProgressiveMode(ImageWriteParam.MODE_DEFAULT);
            p.setSourceRegion(new Rectangle(1, 0, view.getWidth() - 1, view.getHeight()));
            p.setSourceSubsampling(3, 2, 1, 1);
            try (ImageOutputStream out = ImageIO.createImageOutputStream(file)) {
                writer.setOutput(out);
                writer.write(null, new IIOImage(view, null, null), p);
            } finally { writer.dispose(); }
        }
        byte[] bytes = Files.readAllBytes(file.toPath());
        if (bytes[24] != depth || bytes[25] != (indexed ? 3 : 0) || bytes[28] != (interlaced ? 1 : 0)) throw new AssertionError(file + " IHDR");
        BufferedImage image = ImageIO.read(file);
        if (indexed) {
            if (image.getType() != BufferedImage.TYPE_BYTE_INDEXED) throw new AssertionError("lost palette");
            for (int i = 0; i < 256; i++) {
                if (image.getColorModel().getRGB(i) != src.getColorModel().getRGB(i))
                    throw new AssertionError("palette entry " + i);
            }
        }
        int w = sample ? view.getWidth() / 3 : view.getWidth();
        int h = sample ? view.getHeight() / 2 : view.getHeight();
        if (image.getWidth() != w || image.getHeight() != h) throw new AssertionError(file + " dimensions");
        for (int y = 0; y < h; y++)
            for (int x = 0; x < w; x++) {
                int sx = sample ? 3 + 3 * x : 1 + x;
                int sy = sample ? 1 + 2 * y : y;
                int expected = (sx * 251 + sy * 127) & mask;
                if (image.getRaster().getSample(x, y, 0) != expected)
                    throw new AssertionError(file + " at " + x + "," + y);
            }
        if (interlaced) {
            // The first five Adam7 passes fill even columns on even rows.
            ImageReader reader = ImageIO.getImageReadersByFormatName("png").next();
            try (javax.imageio.stream.ImageInputStream in = ImageIO.createImageInputStream(file)) {
                reader.setInput(in);
                ImageReadParam p = reader.getDefaultReadParam();
                p.setSourceProgressivePasses(0, 5);
                BufferedImage preview = reader.read(0, p);
                for (int y = 0; y < h; y++)
                    for (int x = 0; x < w; x++) {
                        int expected = ((x | y) & 1) == 0 ? image.getRaster().getSample(x, y, 0) : 0;
                        if (preview.getRaster().getSample(x, y, 0) != expected)
                            throw new AssertionError(file + " preview at " + x + "," + y);
                    }
            } finally { reader.dispose(); }
        }
        System.out.println(depth + " " + w + "x" + h);
    }
    // Replace only PLTE so that ImageIO.write cannot normalize the gray ramp
    // into a grayscale PNG before we exercise the indexed decoder.
    static void ramp(String name) throws Exception {
        byte[] png = Files.readAllBytes(new File(name).toPath());
        for (int pos = 8; pos + 12 <= png.length;) {
            int size = 0;
            for (int i = 0; i < 4; i++) size = size * 256 + (png[pos + i] & 255);
            if (png[pos + 4] == 'P' && png[pos + 5] == 'L'
                    && png[pos + 6] == 'T' && png[pos + 7] == 'E') {
                if (size != 768) throw new AssertionError(name);
                for (int i = 0; i < size; i++) png[pos + 8 + i] = (byte)(i / 3);
                java.util.zip.CRC32 crc = new java.util.zip.CRC32();
                crc.update(png, pos + 4, size + 4);
                for (int i = 0; i < 4; i++)
                    png[pos + 8 + size + i] = (byte)(crc.getValue() >>> (24 - i * 8));
                BufferedImage image = ImageIO.read(new ByteArrayInputStream(png));
                if (image.getType() != BufferedImage.TYPE_BYTE_INDEXED) throw new AssertionError(name);
                for (int i = 0; i < 256; i++)
                    if (image.getColorModel().getRGB(i) != (0xff000000 | i * 0x010101))
                        throw new AssertionError("gray index " + i);
                int w = image.getWidth(), h = image.getHeight();
                System.out.println(name + " " + java.util.Arrays.hashCode(image.getRGB(0,0,w,h,null,0,w)));
                return;
            }
            pos += size + 12;
        }
        throw new AssertionError(name);
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        for (int depth : new int[]{1, 2, 4, 8, 16}) {
            test(depth, false, false, false, args.length > 0);
            test(depth, false, true, false, args.length > 0);
            test(depth, false, true, true, args.length > 0);
        }
        test(8, true, false, false, args.length > 0);
        test(8, true, true, false, args.length > 0);
        test(8, true, true, true, args.length > 0);
        ramp("indexed8.png");
        ramp("indexed8-sample-adam7.png");
    }
}
