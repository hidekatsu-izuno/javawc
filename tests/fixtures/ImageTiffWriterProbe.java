import java.awt.image.BufferedImage;
import java.io.File;
import java.util.Arrays;
import javax.imageio.*;
import javax.imageio.plugins.tiff.*;
import javax.imageio.stream.ImageOutputStream;

public class ImageTiffWriterProbe {
    static int faxPixel(int x, int y) {
        // Long makeup runs, a black first pixel, narrow stripes and moving edges.
        if (y % 11 == 0) return 0xffffffff;
        if (y % 11 == 1) return 0xff000000;
        if (y % 11 == 2) return (x & 2) == 0 ? 0xff000000 : 0xffffffff;
        return ((x + y) / 13 + (x / 67) + (y / 5)) % 2 == 0 ? 0xffffffff : 0xff000000;
    }
    public static void main(String[] args) throws Exception {
        System.out.println(ImageIO.getImageWritersBySuffix("TIF").hasNext());
        System.out.println(ImageIO.getImageWritersByMIMEType("image/tiff").hasNext());
        System.out.println(ImageIO.getImageWritersByFormatName("unknown").hasNext());
        ImageWriter writer = ImageIO.getImageWritersByFormatName("tIfF").next();
        ImageWriteParam p = writer.getDefaultWriteParam();
        System.out.println(p.canWriteTiles() + "/" + p.canOffsetTiles() + "/" +
                p.getTilingMode() + "/" + p.getCompressionMode());
        System.out.println(Arrays.toString(p.getCompressionTypes()));
        p.setTilingMode(ImageWriteParam.MODE_EXPLICIT);
        try { p.getTileWidth(); throw new AssertionError(); }
        catch (IllegalStateException ok) { System.out.println(ok.getMessage()); }
        try { p.setTiling(16, 16, 1, 0); throw new AssertionError(); }
        catch (UnsupportedOperationException ok) { System.out.println(ok.getMessage()); }
        p.setTiling(16, 16, 0, 0);
        p.unsetTiling();
        try { p.getTileHeight(); throw new AssertionError(); }
        catch (IllegalStateException ok) { System.out.println(ok.getMessage()); }
        for (int i = 0; i < args.length; i++) {
            boolean readOnly = args[i].startsWith("Read");
            String name = readOnly ? args[i].substring(4) : args[i];
            boolean tiled = name.startsWith("Tile");
            String compression = tiled ? name.substring(4) : name;
            boolean fax = compression.equals("RLE") || compression.equals("T4") || compression.equals("T6");
            boolean shared = compression.equals("Shared");
            if (shared) compression = "JPEG";
            boolean jpeg = compression.equals("JPEG");
            boolean small = name.equals("TileRaw");
            int width = small ? 7 : 151, height = small ? 3 : 41;
            if (fax && !tiled) { width = 2701; height = 29; }
            BufferedImage image = new BufferedImage(width, height, fax ? BufferedImage.TYPE_BYTE_BINARY : tiled && !jpeg ?
                    BufferedImage.TYPE_INT_ARGB : BufferedImage.TYPE_INT_RGB);
            for (int y = 0; y < height; y++)
                for (int x = 0; x < width; x++)
                    image.setRGB(x, y, fax ? faxPixel(x, y) : jpeg ? x << 16 | (y * 4) << 8 | 80 : x < 40 ? 0x33333333 : x * 0x1234567 + y * 0x7654321);
            p.setTilingMode(tiled ? ImageWriteParam.MODE_EXPLICIT : ImageWriteParam.MODE_DISABLED);
            if (tiled) p.setTiling(45, 30, 0, 0);
            if (compression.equals("Raw")) p.setCompressionMode(ImageWriteParam.MODE_DISABLED);
            else {
                p.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
                p.setCompressionType(!fax ? compression : compression.equals("RLE") ? "CCITT RLE" :
                        compression.equals("T4") ? "CCITT T.4" : "CCITT T.6");
                if (jpeg) p.setCompressionQuality(shared ? 0.75f : 0.85f);
            }
            File file = new File(name + ".tif");
            if (!readOnly) try (ImageOutputStream out = ImageIO.createImageOutputStream(file)) {
                writer.setOutput(out);
                IIOImage page = new IIOImage(image, null, null);
                if (shared) {
                    var base = BaselineTIFFTagSet.getInstance();
                    var dir = new TIFFDirectory(new TIFFTagSet[]{base}, null);
                    byte[] tables = tiled ? new byte[]{1, 2, 3} : new byte[0];
                    dir.addTIFFField(new TIFFField(base.getTag(347), TIFFTag.TIFF_UNDEFINED, tables.length, tables));
                    page.setMetadata(dir.getAsMetadata());
                }
                writer.write(null, page, p);
            }
            BufferedImage decoded = ImageIO.read(file);
            int[] pixels = decoded.getRGB(0, 0, width, height, null, 0, width);
            if (jpeg) {
                long error = 0;
                for (int y = 0; y < height; y++)
                    for (int x = 0; x < width; x++) {
                        int rgb = pixels[y * width + x];
                        error += Math.abs((rgb >> 16 & 255) - x) + Math.abs((rgb >> 8 & 255) - y * 4)
                                + Math.abs((rgb & 255) - 80);
                    }
                if (error > width * height * 3 * 5) throw new AssertionError(name + " " + error);
                System.out.println(name + " decoded");
                continue;
            }
            if (!Arrays.equals(pixels, image.getRGB(0, 0, width, height, null, 0, width)))
                throw new AssertionError(name);
            System.out.println(name + " " + Arrays.hashCode(pixels));
        }
        ImageIO.setUseCache(false);
        for (String mode : new String[]{"CCITT RLE", "CCITT T.4", "CCITT T.6"}) {
            p.setTilingMode(ImageWriteParam.MODE_DISABLED);
            p.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
            p.setCompressionType(mode);
            try (ImageOutputStream out = ImageIO.createImageOutputStream(new java.io.ByteArrayOutputStream())) {
                writer.setOutput(out);
                var rgb = new BufferedImage(11, 2, BufferedImage.TYPE_INT_RGB);
                try { writer.write(null, new IIOImage(rgb, null, null), p); throw new AssertionError(mode); }
                catch (java.io.IOException expected) {
                    System.out.println(mode + " RGB " + expected.getClass().getName());
                }
            }
        }
        writer.dispose();
    }
}
