import java.awt.Point;
import java.awt.Rectangle;
import java.awt.image.BufferedImage;
import java.io.*;
import java.nio.file.Files;
import java.util.Arrays;
import javax.imageio.*;
import javax.imageio.stream.*;

public class ImagePngPassProbe {
    static void write(File file, int type, int mode, boolean check) throws Exception {
        ImageWriter writer = ImageIO.getImageWritersByFormatName("png").next();
        ImageWriteParam p = writer.getDefaultWriteParam();
        if (!p.canWriteProgressive() || p.getProgressiveMode() != 3) throw new AssertionError();
        try { p.setProgressiveMode(2); throw new AssertionError(); }
        catch (IllegalArgumentException expected) {}
        p.setProgressiveMode(mode);
        if (p.canWriteCompressed()) {
            if (p.getCompressionMode() != 1) throw new AssertionError();
            p.setCompressionMode(2);
            System.out.println(Arrays.toString(p.getCompressionTypes()) + p.getCompressionType()
                    + p.getCompressionQuality() + p.isCompressionLossless()
                    + Arrays.toString(p.getCompressionQualityValues())
                    + Arrays.toString(p.getCompressionQualityDescriptions()));
            p.setCompressionType("Deflate");
            p.setCompressionQuality(0.25f);
            p.unsetCompression();
            if (!"Deflate".equals(p.getCompressionType())) throw new AssertionError();
            if (mode == 0) p.setCompressionMode(0);
        }
        if (check) { writer.dispose(); return; }
        BufferedImage image = new BufferedImage(19, 13, type);
        for (int y = 0; y < 13; y++) for (int x = 0; x < 19; x++) {
            if (type < 10) image.setRGB(x, y, 0x80123456 + x * 257 + y * 65536);
            else image.getRaster().setSample(x, y, 0, 1 + x * 631 + y * 29);
        }
        try (ImageOutputStream out = ImageIO.createImageOutputStream(file)) {
            writer.setOutput(out);
            writer.write(null, new IIOImage(image, null, null), p);
        } finally { writer.dispose(); }
    }

    static void read(File file, int type, int mode, int first, int count, boolean existing) throws Exception {
        ImageReader reader = ImageIO.getImageReadersByFormatName("png").next();
        try (ImageInputStream in = ImageIO.createImageInputStream(file)) {
            reader.setInput(in);
            ImageReadParam p = reader.getDefaultReadParam();
            p.setSourceProgressivePasses(first, count);
            BufferedImage dst = null;
            if (existing) {
                p.setSourceRegion(new Rectangle(1, 1, 17, 12));
                p.setSourceSubsampling(2, 3, 1, 0);
                p.setDestinationOffset(new Point(1, 2));
                dst = new BufferedImage(11, 9, type);
                for (int y = 0; y < 9; y++) for (int x = 0; x < 11; x++) {
                    if (type < 10) dst.setRGB(x, y, 0xff543210);
                    else dst.getRaster().setSample(x, y, 0, 113);
                }
                p.setDestination(dst);
            }
            BufferedImage result = reader.read(0, p);
            if (existing && result != dst) throw new AssertionError();
            int hash = 1;
            for (int y = 0; y < result.getHeight(); y++)
                for (int x = 0; x < result.getWidth(); x++)
                    hash = hash * 31 + (type < 10 ? result.getRGB(x,y) : result.getRaster().getSample(x,y,0));
            System.out.println(type + "/" + mode + "/" + first + "/" + count + "/" + existing + " " + hash);
        } finally { reader.dispose(); }
    }

    static void wideRow() throws Exception {
        // 4105 x 2 RGB. Red is the one-based Adam7 pass number.
        byte[] data = java.util.Base64.getDecoder().decode(
            "iVBORw0KGgoAAAANSUhEUgAAEAkAAAACCAIAAAHcxZXZAAAAQElEQVR4nO3CgQ2AMAwDsJIg+P/j3QG15blSVdeepKruPHeqqqquOk+qqqqqqqr++Lypqqqqqqqqqqqqqqr63QfbG1bNkbeJEAAAAABJRU5ErkJggg==");
        ImageReader reader = ImageIO.getImageReadersByFormatName("png").next();
        try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(data))) {
            reader.setInput(in);
            ImageReadParam p = reader.getDefaultReadParam();
            p.setSourceProgressivePasses(0, 6);
            BufferedImage image = reader.read(0, p);
            for (int x = 4088; x <= 4104; x++) {
                int pass = x % 2 != 0 ? 6 : x % 4 != 0 ? 4 : x % 8 != 0 ? 2 : 1;
                if (image.getRGB(x, 0) != (0xff000203 | (pass << 16))
                        || image.getRGB(x, 1) != 0xff000000) throw new AssertionError("column " + x);
            }
        } finally { reader.dispose(); }
    }

    static void invalidLastPass() throws Exception {
        // The first six passes of this 8x8 RGB PNG use filter 0. The last
        // uses invalid filter 5. Only reads requesting the last pass fail.
        byte[] data = java.util.Base64.getDecoder().decode(
            "iVBORw0KGgoAAAANSUhEUgAAAAgAAAAICAIAAAE8ahlKAAAAGElEQVR4nGPQMLJhgGJcFJU4rMgcGkkAANJJJZVv7FzVAAAAAElFTkSuQmCC");
        ImageReader reader = ImageIO.getImageReadersByFormatName("png").next();
        try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(data))) {
            reader.setInput(in);
            for (int count : new int[]{1, 6, 7, 2}) {
                ImageReadParam p = reader.getDefaultReadParam();
                p.setSourceProgressivePasses(0, count);
                try {
                    BufferedImage image = reader.read(0, p);
                    if (count == 7 || image.getRGB(0,0) != 0xff28323c || image.getRGB(0,1) != 0xff000000)
                        throw new AssertionError("bad pass " + count);
                } catch (IIOException badFilter) {
                    if (count != 7) throw badFilter;
                }
            }
        } finally { reader.dispose(); }
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        wideRow();
        invalidLastPass();
        for (int type : new int[]{1, 2, 10, 11, 12}) {
            for (int mode : new int[]{0, 1, 3}) {
                File file = new File("pass-" + type + "-" + mode + ".png");
                write(file, type, mode, args.length > 0);
                byte[] data = Files.readAllBytes(file.toPath());
                if (data[28] != (mode == 1 ? 1 : 0)) throw new AssertionError("IHDR");
                read(file, type, mode, 0, Integer.MAX_VALUE, false);
                read(file, type, mode, 1, 3, true);
                if (mode == 1) {
                    for (int pass = 0; pass <= 7; pass++) read(file, type, mode, pass, 1, false);
                    read(file, type, mode, 0, 6, false);
                    read(file, type, mode, 2, Integer.MAX_VALUE, false);
                    read(file, type, mode, 0, 6, true);
                }
            }
        }
    }
}
