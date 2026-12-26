import java.awt.image.BufferedImage;
import java.awt.image.Raster;
import java.io.ByteArrayInputStream;
import java.io.File;
import java.util.Base64;
import javax.imageio.*;
import javax.imageio.stream.ImageInputStream;
import javax.imageio.stream.ImageOutputStream;

// Compare the original raster to the decoded TIFF, independently of getRGB.
public class ImageTiffWideProbe {
    static void write(BufferedImage image, File file, int[] bands, boolean tile) throws Exception {
        ImageWriter writer = ImageIO.getImageWritersByFormatName("TIFF").next();
        try (ImageOutputStream out = ImageIO.createImageOutputStream(file)) {
            writer.setOutput(out);
            ImageWriteParam p = writer.getDefaultWriteParam();
            p.setSourceBands(bands);
            if (tile) {
                p.setSourceSubsampling(2, 2, 1, 0);
                p.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
                p.setCompressionType("Deflate");
                p.setTilingMode(ImageWriteParam.MODE_EXPLICIT);
                p.setTiling(16, 16, 0, 0);
            }
            writer.write(null, new IIOImage(image, null, null), p);
        } finally { writer.dispose(); }
    }

    static void transfer(File file, BufferedImage target) throws Exception {
        Raster original = target.getRaster();
        int n = original.getNumBands();
        int w = target.getWidth(), h = target.getHeight();
        BufferedImage view = target.getSubimage(1, 1, w - 1, h - 1);
        int[] before = original.getPixels(0, 0, w, h, (int[]) null);
        ImageReader reader = ImageIO.getImageReadersByFormatName("TIFF").next();
        try (ImageInputStream in = ImageIO.createImageInputStream(file)) {
            reader.setInput(in);
            ImageReadParam p = reader.getDefaultReadParam();
            p.setSourceRegion(new java.awt.Rectangle(0, 0, w - 1, h - 1));
            p.setDestination(view);
            p.setSourceBands(new int[]{0});
            p.setDestinationBands(new int[]{n - 1});
            if (reader.read(0, p) != view) throw new AssertionError("destination " + file);
        } finally { reader.dispose(); }
        for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) for (int b = 0; b < n; b++) {
            int index = (y * w + x) * n + b;
            if (x > 0 && y > 0 && b == n - 1) index = ((y - 1) * w + x - 1) * n;
            if (original.getSample(x, y, b) != before[index])
                throw new AssertionError("transfer " + file + " " + x + "/" + y + "/" + b);
        }
    }

    static void check(BufferedImage src, File file, int[] bands, boolean tile, boolean guest) throws Exception {
        BufferedImage target = ImageIO.read(file);
        if (guest) {
            File copy = new File("copy-" + file.getName());
            if (!ImageIO.write(target, "TIFF", copy)) throw new AssertionError("rewrite " + file);
            // Exercise the ImageReader path separately from ImageIO.read.
            ImageReader reader = ImageIO.getImageReadersByFormatName("TIFF").next();
            try (ImageInputStream in = ImageIO.createImageInputStream(copy)) {
                reader.setInput(in);
                target = reader.read(0, reader.getDefaultReadParam());
            } finally { reader.dispose(); }
        }
        Raster r = target.getRaster();
        int channels = bands == null ? src.getRaster().getNumBands() : bands.length;
        if (r.getNumBands() != channels || r.getWidth() != (tile ? 3 : 7) || r.getHeight() != (tile ? 3 : 5))
            throw new AssertionError("shape " + file);
        if (guest && channels == 2) {
            boolean alpha = bands[1] == 3;
            if (target.getColorModel().hasAlpha() != alpha || target.isAlphaPremultiplied())
                throw new AssertionError("alpha type " + file);
            int a = alpha ? (r.getSample(0,0,1) + 128) / 257 : 255;
            if ((target.getRGB(0,0) >>> 24) != a) throw new AssertionError("alpha value " + file);
        }
        for (int c = 0; c < channels; c++) {
            if (r.getSampleModel().getSampleSize(c) != 16) throw new AssertionError("depth " + file);
            int band = bands == null ? c : bands[c];
            for (int y = 0; y < r.getHeight(); y++) for (int x = 0; x < r.getWidth(); x++) {
                int expected = src.getRaster().getSample(tile ? 2*x+1 : x, tile ? 2*y : y, band);
                if (r.getSample(x,y,c) != expected)
                    throw new AssertionError(file + " " + x + "," + y + "," + c + " expected " + expected
                        + " got " + r.getSample(x,y,c));
            }
        }
        if (guest && channels >= 3) transfer(file, target);
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        int count = 0;
        for (int i = 0; i < 4; i++) {
            byte[] data = Base64.getDecoder().decode(ImagePngWideProbe.DATA[i]);
            BufferedImage src = ImageIO.read(new ByteArrayInputStream(data)).getSubimage(1,1,7,5);
            int[][] orders = src.getRaster().getNumBands() == 3
                ? new int[][]{null,{2,1,0},{2,0},{1}}
                : new int[][]{null,{1,2,0,3},{2,1,0},{1,3},{2,0},{3}};
            for (int j = 0; j < orders.length; j++) for (int mode = 0; mode < 2; mode++) {
                File file = new File("wide-" + i + "-" + j + "-" + mode + ".tif");
                if (args[0].equals("write")) write(src, file, orders[j], mode == 1);
                else check(src, file, orders[j], mode == 1, args[0].equals("roundtrip"));
                count++;
            }
        }
        if (count != 40) throw new AssertionError(count);
        System.out.println("PASS " + count + " TIFF " + args[0]);
    }
}
