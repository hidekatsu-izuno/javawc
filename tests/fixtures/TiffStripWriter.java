// Reference fixture generator, run only on OpenJDK.
import java.awt.image.BufferedImage;
import java.awt.image.IndexColorModel;
import java.io.File;
import javax.imageio.IIOImage;
import javax.imageio.ImageIO;
import javax.imageio.ImageWriteParam;
import javax.imageio.ImageWriter;
import javax.imageio.plugins.tiff.*;
import javax.imageio.stream.ImageOutputStream;

public class TiffStripWriter {
    private static BufferedImage indexed(int bits, boolean ramp) {
        int n = 1 << bits;
        byte[] red = new byte[n], green = new byte[n], blue = new byte[n];
        for (int i = 0; i < n; i++) {
            if (ramp) {
                red[i] = green[i] = blue[i] = (byte) (255 * i / (n - 1));
                continue;
            }
            red[i] = (byte) (i * 13 + 77);
            green[i] = (byte) (i * 17 + 19);
            blue[i] = (byte) (255 - i * 3);
        }
        IndexColorModel palette = new IndexColorModel(bits, n, red, green, blue);
        BufferedImage result = new BufferedImage(53, 37,
                bits == 8 ? BufferedImage.TYPE_BYTE_INDEXED : BufferedImage.TYPE_BYTE_BINARY, palette);
        for (int y = 0; y < result.getHeight(); y++)
            for (int x = 0; x < result.getWidth(); x++)
                result.getRaster().setSample(x, y, 0, (x * 5 + y * 31) % n);
        return result;
    }

    public static void main(String[] args) throws Exception {
        BufferedImage raster = new BufferedImage(151, 41, BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < raster.getHeight(); y++)
            for (int x = 0; x < raster.getWidth(); x++)
                raster.setRGB(x, y, x < 80 ? 0x333333 : (x * 0x123456 + y));
        for (String name : args) {
            boolean tiled = name.startsWith("Tile");
            String compression = tiled ? name.substring(4) : name;
            BufferedImage image = raster;
            if (compression.startsWith("Palette")) {
                image = indexed(Integer.parseInt(compression.substring(7)), false);
                compression = "LZW";
            } else if (compression.startsWith("Ramp")) {
                image = indexed(Integer.parseInt(compression.substring(4)), true);
                compression = "LZW";
            }
            boolean tables = compression.equals("Tables");
            if (tables) {
                compression = "JPEG";
                image = new BufferedImage(96, 64, BufferedImage.TYPE_INT_RGB);
                for (int y = 0; y < image.getHeight(); y++)
                    for (int x = 0; x < image.getWidth(); x++)
                        image.setRGB(x, y, (x / 16 + y / 16) * 0x181818);
            }
            ImageWriter writer = ImageIO.getImageWritersByFormatName("TIFF").next();
            try (ImageOutputStream out = ImageIO.createImageOutputStream(new File(name + ".tif"))) {
                writer.setOutput(out);
                ImageWriteParam params = writer.getDefaultWriteParam();
                if (tiled) {
                    params.setTilingMode(ImageWriteParam.MODE_EXPLICIT);
                    params.setTiling(48, 32, 0, 0);
                }
                if (compression.equals("Raw")) {
                    params.setCompressionMode(ImageWriteParam.MODE_DISABLED);
                } else {
                    params.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
                    params.setCompressionType(compression);
                }
                IIOImage page = new IIOImage(image, null, null);
                if (tables) {
                    // Match the default quantization tables in the generated
                    // tables-only stream instead of the TIFF quality default.
                    params.setCompressionQuality(0.75f);
                    var base = BaselineTIFFTagSet.getInstance();
                    var dir = new TIFFDirectory(new TIFFTagSet[]{base}, null);
                    dir.addTIFFField(new TIFFField(base.getTag(347), TIFFTag.TIFF_UNDEFINED, 0, new byte[0]));
                    page.setMetadata(dir.getAsMetadata());
                }
                writer.write(null, page, params);
            } finally {
                writer.dispose();
            }
            if (name.equals("TileDeflate")) {
                // Break only the first tile. Header and last tile must remain readable.
                var reader = ImageIO.getImageReadersByFormatName("TIFF").next();
                File original = new File(name + ".tif");
                try (var in = ImageIO.createImageInputStream(original)) {
                    reader.setInput(in);
                    var dir = TIFFDirectory.createFromMetadata(reader.getImageMetadata(0));
                    byte[] bytes = java.nio.file.Files.readAllBytes(original.toPath());
                    bytes[dir.getTIFFField(324).getAsInt(0)] = 0;
                    java.nio.file.Files.write(new File("Damaged.tif").toPath(), bytes);
                } finally {
                    reader.dispose();
                }
            }
            if (tables) {
                var reader = ImageIO.getImageReadersByFormatName("TIFF").next();
                try (var in = ImageIO.createImageInputStream(new File(name + ".tif"))) {
                    reader.setInput(in);
                    var dir = TIFFDirectory.createFromMetadata(reader.getImageMetadata(0));
                    if (!dir.containsTIFFField(347) || dir.getTIFFField(347).getCount() <= 4 ||
                            dir.getTIFFField(tiled ? 324 : 273).getCount() < 2)
                        throw new AssertionError("Missing shared JPEG tables or multiple blocks");
                } finally {
                    reader.dispose();
                }
            }
        }
    }
}
