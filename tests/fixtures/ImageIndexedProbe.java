import java.awt.Point;
import java.awt.Rectangle;
import java.awt.image.*;
import java.io.*;
import java.util.Arrays;
import javax.imageio.*;
import javax.imageio.stream.ImageInputStream;
import javax.imageio.stream.ImageOutputStream;

public class ImageIndexedProbe {
    static boolean check;
    static boolean repeat;
    static boolean bmpBand;

    static void channels(IndexColorModel cm, int[] table) {
        int n = table.length;
        byte[] r = new byte[n], g = new byte[n], b = new byte[n], a = new byte[n];
        cm.getReds(r);
        cm.getGreens(g);
        cm.getBlues(b);
        cm.getAlphas(a);
        for (int i = 0; i < cm.getNumComponents(); i++)
            if (cm.getComponentSize(i) != 8) throw new AssertionError("component " + i);
        ColorModel model = cm;
        for (int i = 0; i < n; i++) {
            byte[] pixel = {(byte) i};
            int argb = (a[i] << 24) | ((r[i] & 255) << 16) | ((g[i] & 255) << 8) | (b[i] & 255);
            if (argb != table[i] || cm.getRed(i) != (r[i] & 255) || cm.getGreen(i) != (g[i] & 255)
                    || cm.getBlue(i) != (b[i] & 255) || cm.getAlpha(i) != (a[i] & 255)
                    || model.getRed(pixel) != cm.getRed(i) || model.getGreen(pixel) != cm.getGreen(i)
                    || model.getBlue(pixel) != cm.getBlue(i) || model.getAlpha(pixel) != cm.getAlpha(i))
                throw new AssertionError("channel " + i);
        }
    }

    static void roundTrip(BufferedImage view, File source, String format) throws Exception {
        File result = new File(source.getName() + ".out." + format);
        if (!check && !ImageIO.write(view, format, result)) throw new AssertionError(format);
        BufferedImage decoded = ImageIO.read(result);
        int w = view.getWidth(), h = view.getHeight();
        if (decoded.getWidth() != w || decoded.getHeight() != h
                || !Arrays.equals(decoded.getRGB(0, 0, w, h, null, 0, w),
                                  view.getRGB(0, 0, w, h, null, 0, w)))
            throw new AssertionError(result.getName());
        if (format.equals("gif") || format.equals("tif")) {
            IndexColorModel before = (IndexColorModel) view.getColorModel();
            IndexColorModel after = (IndexColorModel) decoded.getColorModel();
            if (before.getMapSize() != after.getMapSize()) throw new AssertionError("map size");
            for (int i = 0; i < before.getMapSize(); i++)
                if (before.getRGB(i) != after.getRGB(i)) throw new AssertionError("palette " + i);
            for (int y = 0; y < h; y++) for (int x = 0; x < w; x++)
                if (view.getRaster().getSample(x, y, 0) != decoded.getRaster().getSample(x, y, 0))
                    throw new AssertionError("sample " + result.getName());
        }
        selectedBand(view, source, format);
    }

    static void selectedBand(BufferedImage view, File source, String format) throws Exception {
        File result = new File(source.getName() + ".band." + format);
        if (!check) {
            ImageWriter writer = ImageIO.getImageWritersBySuffix(format).next();
            try (ImageOutputStream output = ImageIO.createImageOutputStream(result)) {
                writer.setOutput(output);
                ImageWriteParam p = writer.getDefaultWriteParam();
                // The OpenJDK BMP writer drops the image's color model when
                // a band list is supplied. Exercise that path separately.
                if (!format.equals("bmp") || bmpBand) p.setSourceBands(new int[] {0});
                p.setSourceSubsampling(2, 1, 1, 0);
                if (format.equals("png")) p.setProgressiveMode(ImageWriteParam.MODE_DEFAULT);
                writer.write(null, new IIOImage(view, null, null), p);
            } finally {
                writer.dispose();
            }
        }
        BufferedImage actual = ImageIO.read(result);
        if (actual.getWidth() != 5 || actual.getHeight() != 5
                || !(actual.getColorModel() instanceof IndexColorModel))
            throw new AssertionError("band layout " + result.getName());
        for (int y = 0; y < 5; y++) for (int x = 0; x < 5; x++)
            if (actual.getRGB(x, y) != view.getRGB(2*x + 1, y))
                throw new AssertionError("band color " + result.getName());
    }

    static void show(BufferedImage image) {
        IndexColorModel cm = (IndexColorModel) image.getColorModel();
        int width = image.getWidth(), height = image.getHeight();
        int[] table = new int[cm.getMapSize()];
        cm.getRGBs(table);
        channels(cm, table);
        int samples = 1;
        for (int y = 0; y < height; y++) for (int x = 0; x < width; x++)
            samples = 31 * samples + image.getRaster().getSample(x, y, 0);
        System.out.println(image.getType() + " " + width + "x" + height + " " + cm.getPixelSize()
            + " " + cm.getMapSize() + " " + cm.hasAlpha() + " " + cm.getTransparentPixel()
            + " " + cm.getTransparency() + " " + image.getTransparency()
            + " " + cm.getNumComponents() + " " + Arrays.toString(cm.getComponentSize())
            + " " + cm.isValid(table.length) + " " + cm.getRGB(table.length)
            + " " + Arrays.hashCode(table) + " " + samples + " "
            + Arrays.hashCode(image.getRGB(0, 0, width, height, null, 0, width)));
    }

    static void probe(File file) throws Exception {
        System.out.println(file.getName());
        BufferedImage image = ImageIO.read(file);
        show(image);
        String suffix = file.getName().substring(file.getName().lastIndexOf('.') + 1);
        ImageReader reader = ImageIO.getImageReadersBySuffix(suffix).next();
        try (ImageInputStream input = ImageIO.createImageInputStream(file);
             ImageInputStream region = ImageIO.createImageInputStream(file)) {
            reader.setInput(input);
            show(reader.read(0));
            if (!repeat) {
                reader.reset();
                reader.setInput(region);
            }
            ImageReadParam p = reader.getDefaultReadParam();
            p.setSourceRegion(new Rectangle(1, 1, 11, 5));
            p.setSourceSubsampling(2, 2, 1, 0);
            p.setDestinationOffset(new Point(2, 1));
            if (file.getName().startsWith("adam")) {
                p.setSourceBands(new int[] {0});
                p.setDestinationBands(new int[] {0});
                p.setSourceProgressivePasses(0, 5);
            }
            show(reader.read(0, p));
        } finally {
            reader.dispose();
        }
        BufferedImage view = image.getSubimage(1, 1, 11, 5);
        if (view.getColorModel() != image.getColorModel()) throw new AssertionError("lost color model");
        IndexColorModel cm = (IndexColorModel) view.getColorModel();
        int[] colors = {cm.getRGB(0), cm.getRGB(1), 0xff008aff, 0x00000000, 0x88331a0a, 0xffbbbb59};
        for (int i = 0; i < colors.length; i++) {
            view.setRGB(i, 0, colors[i]);
            byte[] index = (byte[]) cm.getDataElements(colors[i], null);
            System.out.print((index[0] & 255) + "/" + view.getRaster().getSample(i, 0, 0) + " ");
        }
        System.out.println();
        show(view);
        show(image);
        roundTrip(view, file, "png");
        if (!suffix.equals("png")) roundTrip(view, file, suffix);
    }

    static void indexedDestination(int bits, boolean interlaced) throws Exception {
        // Deliberately different source and destination transparency. The
        // reader must copy indices and leave the destination palette intact.
        BufferedImage parent = ImageIO.read(new File("mask" + bits + ".png"));
        ColorModel original = parent.getColorModel();
        BufferedImage view = parent.getSubimage(1, 1, 11, 5);
        File source = new File((interlaced ? "adam" : "alpha") + bits + ".png");
        ImageReader reader = ImageIO.getImageReadersByFormatName("png").next();
        try (ImageInputStream input = ImageIO.createImageInputStream(source)) {
            reader.setInput(input);
            ImageReadParam p = reader.getDefaultReadParam();
            p.setDestination(view);
            p.setSourceSubsampling(2, 2, 0, 0);
            p.setDestinationOffset(new Point(2, 1));
            if (interlaced) p.setSourceProgressivePasses(1, 4);
            if (reader.read(0, p) != view || view.getColorModel() != original)
                throw new AssertionError("replaced destination or palette");
            System.out.println("destination " + source.getName());
            show(parent);
        } finally {
            reader.dispose();
        }
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        check = Arrays.asList(args).contains("check");
        repeat = Arrays.asList(args).contains("repeat");
        bmpBand = Arrays.asList(args).contains("bmpBand");
        if (bmpBand) {
            for (int bits : new int[] {1, 4, 8}) {
                File file = new File("full" + bits + ".bmp");
                BufferedImage view = ImageIO.read(file).getSubimage(1, 1, 11, 5);
                try {
                    selectedBand(view, file, "bmp");
                    System.out.println(file.getName() + " ok");
                } catch (RuntimeException ex) {
                    System.out.println(file.getName() + " " + ex.getClass().getName());
                }
            }
            return;
        }
        if (Arrays.asList(args).contains("gif")) {
            for (int bits = 1; bits <= 8; bits++) {
                probe(new File("global" + bits + ".gif"));
                probe(new File("local" + bits + ".gif"));
            }
            return;
        }
        if (Arrays.asList(args).contains("tiff")) {
            for (int bits : new int[] {1, 2, 4, 8}) probe(new File("full" + bits + ".tif"));
            return;
        }
        for (int bits : new int[] {1, 2, 4, 8}) {
            indexedDestination(bits, false);
            indexedDestination(bits, true);
            if (bits != 2) probe(new File("full" + bits + ".bmp"));
            if (bits > 2) probe(new File("short" + bits + ".bmp"));
            for (String prefix : new String[]{"full", "short", "alpha", "mask", "adam"})
                probe(new File(prefix + bits + ".png"));
        }
    }
}
