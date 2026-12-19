import java.awt.image.BufferedImage;
import java.awt.image.ComponentSampleModel;
import java.io.File;
import javax.imageio.*;
import javax.imageio.stream.ImageInputStream;

public class ImageDestinationProbe {
    // A solid 8x4 JPEG with three unsampled components. Change only
    // APP14 and the matching component IDs in the frame and scan headers.
    private static void jpeg(File file, int source) throws Exception {
        byte[] data = java.util.Base64.getDecoder().decode(
                "/9j/7gAOQWRvYmUAZAAAAAAA/9sAQwACAQEBAQECAQEBAgICAgIEAwICAgIFBAQDBAYFBgYGBQYG"
                + "BgcJCAYHCQcGBggLCAkKCgoKCgYICwwLCgwJCgoK/9sAQwECAgICAgIFAwMFCgcGBwoKCgoKCgoK"
                + "CgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoK/8AAEQgABAAIA1IRAEcR"
                + "AUIRAf/EABQAAQAAAAAAAAAAAAAAAAAAAAj/xAAUEAEAAAAAAAAAAAAAAAAAAAAA/8QAFAEBAAAA"
                + "AAAAAAAAAAAAAAAACP/EABQRAQAAAAAAAAAAAAAAAAAAAAD/2gAMA1IARxFCEQA/ABGP5mP/2Q==");
        if (source == -3) {
            for (int i = 0; i < 3; i++) {
                data[166 + i * 3] = (byte)(i + 1);
                data[268 + i * 2] = (byte)(i + 1);
            }
        } else if (source == -4) {
            data[17] = 1; // Adobe YCbCr with R,G,B identifiers
        } else if (source == -5) {
            System.arraycopy(data, 18, data, 2, data.length - 18);
            data = java.util.Arrays.copyOf(data, data.length - 16);
        }
        try (java.io.FileOutputStream out = new java.io.FileOutputStream(file)) {
            out.write(data);
        }
    }

    private static void report(BufferedImage out) {
        int hash = 1;
        for (int y = 0; y < out.getHeight(); y++)
            for (int x = 0; x < out.getWidth(); x++)
                hash = hash * 31 + out.getRGB(x, y);
        System.out.print(out.getType() + " " + hash);
        if (out.getSampleModel() instanceof ComponentSampleModel) {
            ComponentSampleModel m = (ComponentSampleModel) out.getSampleModel();
            System.out.print(" " + java.util.Arrays.toString(m.getBandOffsets()));
            for (int i = 0; i < m.getNumBands(); i++)
                System.out.print(" " + m.getOffset(1, 0, i));
        }
        System.out.println();
    }

    public static void main(String[] args) throws Exception {
        for (String format : new String[]{"jpeg", "gif", "bmp", "wbmp", "png", "tiff"}) {
            if (format.equals("tiff") && args[0].equals("8")) continue;
            int[] sources = format.equals("tiff") ? new int[]{5, 6, 7, 10, 11, 12, 13}
                    : format.equals("jpeg") ? new int[]{5, 10, 12, 13, -2, -3, -4, -5}
                    : new int[]{5, 10, 12, 13, 0, -1};
            for (int source : sources) {
                if (format.equals("wbmp") && source != 12) continue;
                if (source == 0 && !format.equals("png")) continue;
                if (source == -1 && !format.equals("gif") && !format.equals("png")) continue;
                File file = new File(format + source + ".img");
                if (args.length == 1 && source <= -2) {
                    jpeg(file, source);
                } else if (args.length == 1) {
                    // Reuse the GIF writer's two-color nonstandard palette.
                    BufferedImage image;
                    if (format.equals("png") && source <= 0) {
                        image = ImageIO.read(new File(source == 0 ? "gif5.img" : "gif-1.img"));
                    } else {
                        image = new BufferedImage(8, 4, source == -1 ? BufferedImage.TYPE_INT_ARGB : source);
                        image.setRGB(0, 0, 0xff804020);
                    }
                    if (!ImageIO.write(image, format, file)) throw new AssertionError(format);
                }
                System.out.print(format + source + "/direct ");
                report(ImageIO.read(file));
                for (int type = 0; type <= 13; type++) {
                    ImageReader reader = ImageIO.getImageReadersByFormatName(format).next();
                    System.out.print(format + source + "/" + type + " ");
                    try (ImageInputStream in = ImageIO.createImageInputStream(file)) {
                        reader.setInput(in);
                        ImageReadParam p = reader.getDefaultReadParam();
                        if (type != 0)
                            p.setDestinationType(ImageTypeSpecifier.createFromBufferedImageType(type));
                        report(reader.read(0, p));
                    } catch (Exception ex) {
                        System.out.println(ex.getClass().getName());
                    } finally {
                        reader.dispose();
                    }
                }
            }
        }
    }
}
