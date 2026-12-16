import java.awt.Point;
import java.awt.image.BufferedImage;
import java.io.File;
import javax.imageio.*;
import javax.imageio.stream.*;

public class ImageTiffGrayProbe {
    static void write(File file, int kind, String mode) throws Exception {
        BufferedImage parent = new BufferedImage(149, 81, kind);
        BufferedImage view = parent.getSubimage(3, 2, 139, 75);
        for (int y = 0; y < 75; y++) for (int x = 0; x < 139; x++) {
            int sample = x == 0 ? 65535 : (x * 1237 + y * 337) & 65535;
            view.getRaster().setSample(x, y, 0, sample);
        }
        if (mode.endsWith("JPEG")) {
            // Align the constant areas to complete DCT blocks, also after subsampling.
            view = view.getSubimage(0, 0, 128, 64);
            for (int y = 0; y < 64; y++) for (int x = 0; x < 128; x++)
                view.getRaster().setSample(x, y, 0, x < 64 ? 64 : 192);
        }
        if (mode.equals("default")) {
            if (!ImageIO.write(view, "TIFF", file)) throw new AssertionError();
            return;
        }
        ImageWriter writer = ImageIO.getImageWritersByFormatName("tiff").next();
        try (ImageOutputStream out = ImageIO.createImageOutputStream(file)) {
            writer.setOutput(out);
            ImageWriteParam p = writer.getDefaultWriteParam();
            p.setSourceBands(new int[]{0});
            if (mode.startsWith("Tile")) {
                p.setTilingMode(ImageWriteParam.MODE_EXPLICIT);
                p.setTiling(32, 16, 0, 0);
                p.setSourceSubsampling(2, 2, 1, 1);
                mode = mode.substring(4);
            }
            if (mode.equals("Raw")) p.setCompressionMode(ImageWriteParam.MODE_DISABLED);
            else {
                p.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
                p.setCompressionType(mode);
            }
            writer.write(null, new IIOImage(view, null, null), p);
        } finally { writer.dispose(); }
    }

    static void show(BufferedImage image) {
        int hash = 1;
        for (int y = 0; y < image.getHeight(); y++) for (int x = 0; x < image.getWidth(); x++)
            hash = 31 * hash + image.getRaster().getSample(x, y, 0);
        if (image.getType() == 12 || image.getType() == 13) {
            int w = image.getWidth(), h = image.getHeight();
            System.out.print(java.util.Arrays.hashCode(image.getRGB(0, 0, w, h, null, 0, w)) + " ");
        }
        System.out.println(image.getType() + " " + image.getWidth() + "x" + image.getHeight()
            + " " + image.getRaster().getNumBands() + " " + hash);
    }

    static void read(File file, int kind) throws Exception {
        ImageReader reader = ImageIO.getImageReadersByFormatName("tiff").next();
        try (ImageInputStream in = ImageIO.createImageInputStream(file)) {
            reader.setInput(in);
            ImageReadParam p = reader.getDefaultReadParam();
            p.setSourceSubsampling(3, 2, 1, 0);
            p.setDestinationOffset(new Point(1, 2));
            p.setSourceBands(new int[]{0});
            if (kind != 0) {
                BufferedImage parent = new BufferedImage(56, 47, kind);
                p.setDestination(parent.getSubimage(3, 1, 50, 43));
            }
            show(reader.read(0, p));
        } finally { reader.dispose(); }
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        for (int kind : new int[]{10, 11, 12, 13}) {
            for (String mode : new String[]{"default","Raw","LZW","Deflate","PackBits","TileRaw","TileLZW","TileDeflate","TilePackBits","JPEG","TileJPEG"}) {
                File file = new File("gray" + kind + mode + ".tif");
                if (kind >= 11 && mode.endsWith("JPEG")) {
                    try { write(file, kind, mode); System.out.println("accepted"); }
                    catch (Exception e) { System.out.println(e.getClass().getName()); }
                    continue;
                }
                if (args.length == 0) write(file, kind, mode);
                System.out.print(file.getName() + " ");
                show(ImageIO.read(file));
                for (int target : new int[]{0,10,11,1}) read(file, target);
            }
        }
    }
}
