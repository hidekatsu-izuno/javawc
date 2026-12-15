// OpenJDK checks the actual file structure and pixels produced by the guest.
import java.awt.image.BufferedImage;
import java.io.File;
import java.util.Arrays;
import javax.imageio.ImageIO;
import javax.imageio.ImageReader;
import javax.imageio.plugins.tiff.TIFFDirectory;
import javax.imageio.stream.ImageInputStream;

public class TiffOutputCheck {
    public static void main(String[] names) throws Exception {
        for (String name : names) {
            boolean tiled = name.startsWith("Tile");
            String codec = tiled ? name.substring(4) : name;
            int compression;
            switch (codec) {
                case "Raw": compression = 1; break;
                case "RLE": compression = 2; break;
                case "T4": compression = 3; break;
                case "T6": compression = 4; break;
                case "Shared":
                case "JPEG": compression = 7; break;
                case "LZW": compression = 5; break;
                case "ZLib": compression = 8; break;
                case "PackBits": compression = 32773; break;
                case "Deflate": compression = 32946; break;
                default: throw new AssertionError(name);
            }
            ImageReader reader = ImageIO.getImageReadersByFormatName("tiff").next();
            try (ImageInputStream in = ImageIO.createImageInputStream(new File(name + ".tif"))) {
                reader.setInput(in);
                TIFFDirectory dir = TIFFDirectory.createFromMetadata(reader.getImageMetadata(0));
                if (dir.getTIFFField(259).getAsInt(0) != compression || reader.isImageTiled(0) != tiled)
                    throw new AssertionError(name);
                if (tiled && (reader.getTileWidth(0) != 48 || reader.getTileHeight(0) != 32))
                    throw new AssertionError(name);
                if (compression >= 2 && compression <= 4) {
                    if (dir.getTIFFField(262).getAsInt(0) != 0 || reader.getRawImageType(0).getBitsPerBand(0) != 1)
                        throw new AssertionError(name + " bilevel");
                    if (compression == 3 && dir.getTIFFField(292).getAsInt(0) != 1)
                        throw new AssertionError(name + " T4Options");
                    if (compression == 4 && dir.containsTIFFField(293) && dir.getTIFFField(293).getAsInt(0) != 0)
                        throw new AssertionError(name + " T6Options");
                    // Compare each compressed payload independently of IFD layout and byte order.
                    var offsets = dir.getTIFFField(tiled ? 324 : 273);
                    var counts = dir.getTIFFField(tiled ? 325 : 279);
                    var digest = java.security.MessageDigest.getInstance("SHA-256");
                    try (var file = new java.io.RandomAccessFile(name + ".tif", "r")) {
                        for (int i = 0; i < offsets.getCount(); i++) {
                            file.seek(offsets.getAsLong(i));
                            byte[] block = new byte[counts.getAsInt(i)];
                            file.readFully(block);
                            System.out.println(name + " block " + i + " " +
                                    java.util.Base64.getEncoder().encodeToString(digest.digest(block)));
                        }
                    }
                }
                if (dir.containsTIFFField(347) != codec.equals("Shared"))
                    throw new AssertionError(name + " JPEGTables");
                if (codec.equals("Shared")) {
                    byte[] tables = dir.getTIFFField(347).getAsBytes();
                    if (tables.length <= 4 || tables[0] != -1 || tables[1] != (byte)0xd8 ||
                            tables[tables.length - 2] != -1 || tables[tables.length - 1] != (byte)0xd9)
                        throw new AssertionError(name + " invalid tables stream");
                    var offsets = dir.getTIFFField(tiled ? 324 : 273);
                    var counts = dir.getTIFFField(tiled ? 325 : 279);
                    if (offsets.getCount() < 2) throw new AssertionError(name);
                    try (var file = new java.io.RandomAccessFile(name + ".tif", "r")) {
                        for (int i = 0; i < offsets.getCount(); i++) {
                            file.seek(offsets.getAsLong(i));
                            long end = file.getFilePointer() + counts.getAsLong(i);
                            if (file.readUnsignedShort() != 0xffd8) throw new AssertionError(name);
                            for (;;) {
                                int marker = file.readUnsignedShort();
                                if (marker == 0xffda) break;
                                if (marker == 0xffdb || marker == 0xffc4)
                                    throw new AssertionError(name + " duplicate table");
                                int size = file.readUnsignedShort();
                                if (size < 2 || file.getFilePointer() + size - 2 >= end)
                                    throw new AssertionError(name + " invalid segment");
                                file.skipBytes(size - 2);
                            }
                        }
                    }
                }
                BufferedImage image = reader.read(0);
                int[] pixels = image.getRGB(0, 0, image.getWidth(), image.getHeight(), null, 0, image.getWidth());
                if (compression == 7) {
                    if (image.getWidth() != 151 || image.getHeight() != 41) throw new AssertionError(name);
                    long error = 0;
                    for (int i = 0; i < pixels.length; i++) {
                        int rgb = pixels[i];
                        error += Math.abs((rgb >> 16 & 255) - i % 151)
                                + Math.abs((rgb >> 8 & 255) - (i / 151) * 4) + Math.abs((rgb & 255) - 80);
                    }
                    if (error > pixels.length * 3 * 5) throw new AssertionError(name + " " + error);
                    System.out.println(name + " decoded");
                } else {
                    System.out.println(name + " " + Arrays.hashCode(pixels));
                }
            } finally {
                reader.dispose();
            }
        }
    }
}
