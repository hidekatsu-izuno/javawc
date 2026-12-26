import java.awt.image.BufferedImage;
import java.io.File;
import java.util.Arrays;
import javax.imageio.*;
import javax.imageio.stream.ImageOutputStream;

public class ImageTiffBandsProbe {
    static BufferedImage source(int kind) {
        BufferedImage parent = new BufferedImage(47, 43, kind);
        BufferedImage view = parent.getSubimage(3, 2, 41, 39);
        for (int y = 0; y < 39; y++) {
            for (int x = 0; x < 41; x++) {
                view.setRGB(x, y, 0x81234567 + x * 65537 + y * 256);
            }
        }
        return view;
    }

    static void write(File file, int kind, int[] order, boolean tile) throws Exception {
        BufferedImage view = source(kind);
        ImageWriter writer = ImageIO.getImageWritersByFormatName("tiff").next();
        try (ImageOutputStream out = ImageIO.createImageOutputStream(file)) {
            writer.setOutput(out);
            ImageWriteParam p = writer.getDefaultWriteParam();
            p.setSourceBands(order);
            if (tile) {
                p.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
                p.setCompressionType("Deflate");
                p.setTilingMode(ImageWriteParam.MODE_EXPLICIT);
                p.setTiling(16, 16, 0, 0);
                p.setSourceSubsampling(2, 2, 1, 1);
            }
            writer.write(null, new IIOImage(view, null, null), p);
        } finally {
            writer.dispose();
        }
    }

    // OpenJDK writes the original SamplesPerPixel for a subset. Use the
    // source raster as the oracle and read the guest files in both VMs.
    static void reduced(boolean generate) throws Exception {
        for (int kind = 1; kind <= 7; kind++) {
            BufferedImage input = source(kind);
            boolean alpha = input.getRaster().getNumBands() == 4;
            int[][] orders = alpha
                    ? new int[][]{{0},{3},{2,1,0},{3,0,2},{0,3},{3,0},{2,0}}
                    : new int[][]{{0},{2},{2,0}};
            for (int[] order : orders) for (boolean tile : new boolean[]{false, true}) {
                String name = "reduced-" + kind + "-";
                for (int b : order) name += b;
                File file = new File(name + (tile ? "-tile.tif" : ".tif"));
                if (generate) write(file, kind, order, tile);
                BufferedImage out = ImageIO.read(file);
                int w = tile ? 20 : 41, h = tile ? 19 : 39;
                if (out == null || out.getWidth() != w || out.getHeight() != h
                        || out.getRaster().getNumBands() != order.length)
                    throw new AssertionError(file);
                if (order.length == 2) {
                    // OpenJDK reads an unspecified extra byte as unassociated alpha.
                    boolean transparency = !generate || order[1] == 3;
                    if (out.getColorModel().hasAlpha() != transparency ||
                            out.isAlphaPremultiplied() != (order[1] == 3 && input.isAlphaPremultiplied()))
                        throw new AssertionError("extra sample " + file);
                    int expectedAlpha = transparency ? out.getRaster().getSample(0, 0, 1) : 255;
                    if ((out.getRGB(0, 0) >>> 24) != expectedAlpha)
                        throw new AssertionError("alpha " + file);
                }
                for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
                    int sx = tile ? 2*x+1 : x, sy = tile ? 2*y+1 : y;
                    for (int b = 0; b < order.length; b++) {
                        int want = input.getRaster().getSample(sx, sy, order[b]);
                        int got = out.getRaster().getSample(x, y, b);
                        if (got != want) throw new AssertionError(file + " " + x + "/" + y
                                + "/" + b + " expected " + want + " got " + got);
                    }
                }
            }
        }
        System.out.println("PASS TIFF reduced bands");
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        if (args.length > 0 && args[0].startsWith("reduced")) {
            reduced(args[0].equals("reduced-write"));
            return;
        }
        for (int kind = 1; kind <= 7; kind++) {
            boolean alpha = kind == 2 || kind == 3 || kind == 6 || kind == 7;
            int[][] orders = alpha ? new int[][]{{0,1,2,3},{2,1,0,3},{3,0,1,2},{2,3,1,0}}
                                   : new int[][]{{0,1,2},{2,1,0},{1,2,0}};
            for (int[] order : orders) {
                for (boolean tile : new boolean[]{false, true}) {
                    String name = "type" + kind + "-";
                    for (int band : order) name += band;
                    File file = new File(name + (tile ? "-tile.tif" : ".tif"));
                    if (args.length == 0) write(file, kind, order, tile);
                    BufferedImage image = ImageIO.read(file);
                    int w = image.getWidth(), h = image.getHeight();
                    int samples = 1;
                    for (int b = 0; b < image.getRaster().getNumBands(); b++) {
                        samples = 31 * samples + image.getRaster().getSample(0, 0, b);
                        samples = 31 * samples + image.getRaster().getSample(w - 1, h - 1, b);
                    }
                    System.out.println(kind + " " + Arrays.toString(order) + " " + w + "x" + h
                        + " " + image.isAlphaPremultiplied() + " " + samples
                        + " " + Arrays.hashCode(image.getRGB(0, 0, w, h, null, 0, w)));
                }
            }
        }
    }
}
