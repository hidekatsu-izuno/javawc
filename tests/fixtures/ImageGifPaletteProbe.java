import java.awt.Point;
import java.awt.image.BufferedImage;
import java.awt.image.IndexColorModel;
import java.io.File;
import java.nio.file.Files;
import java.util.Arrays;
import javax.imageio.*;
import javax.imageio.stream.*;

public class ImageGifPaletteProbe {
    static void write(File file, int type, int mode) throws Exception {
        BufferedImage parent = new BufferedImage(61, 47, type);
        BufferedImage image = parent.getSubimage(4, 3, 51, 39);
        for (int y = 0; y < 39; y++) for (int x = 0; x < 51; x++)
            image.getRaster().setSample(x, y, 0, (x * 37 + y * 13) & 255);
        if (mode < 0) {
            if (!ImageIO.write(image, "GIF", file)) throw new AssertionError();
            return;
        }
        ImageWriter writer = ImageIO.getImageWritersByFormatName("gif").next();
        try (ImageOutputStream out = ImageIO.createImageOutputStream(file)) {
            writer.setOutput(out);
            ImageWriteParam p = writer.getDefaultWriteParam();
            p.setProgressiveMode(mode);
            p.setSourceBands(new int[]{0});
            p.setSourceSubsampling(2, 3, 1, 2);
            writer.write(null, new IIOImage(image, null, null), p);
        } finally { writer.dispose(); }
    }

    static void show(BufferedImage image) {
        int w = image.getWidth(), h = image.getHeight();
        int hash = 1;
        for (int y = 0; y < h; y++) for (int x = 0; x < w; x++)
            hash = hash * 31 + image.getRaster().getSample(x, y, 0);
        System.out.println(image.getType() + " " + w + "x" + h + " " + hash + " "
            + Arrays.hashCode(image.getRGB(0,0,w,h,null,0,w)));
    }

    static void read(File file, int count, int type) throws Exception {
        ImageReader reader = ImageIO.getImageReadersByFormatName("gif").next();
        try (ImageInputStream input = ImageIO.createImageInputStream(file)) {
            reader.setInput(input);
            ImageReadParam p = reader.getDefaultReadParam();
            p.setSourceProgressivePasses(0, count);
            p.setSourceSubsampling(2, 2, 1, 0);
            p.setDestinationOffset(new Point(1, 2));
            if (type != 0) {
                BufferedImage dest = new BufferedImage(38, 30, type).getSubimage(2, 3, 31, 24);
                for (int y = 0; y < 24; y++) for (int x = 0; x < 31; x++)
                    dest.getRaster().setSample(x, y, 0, 97);
                p.setDestination(dest);
            }
            show(reader.read(0, p));
        } finally { reader.dispose(); }
    }

    static void packed(int bits, boolean check) throws Exception {
        // The PNG supplies a 4- or 16-level IndexColorModel on every target JDK.
        String png = bits == 2
            ? "iVBORw0KGgoAAAANSUhEUgAAABEAAAACAgAAAADR9HCyAAAAD0lEQVR4nGOQBoIGBjAJAAmIAdmjj5zHAAAAAElFTkSuQmCC"
            : "iVBORw0KGgoAAAANSUhEUgAAABEAAAACBAAAAABetIUSAAAAFUlEQVR4nGNgVHZN71x99n0BA5wFAEjsCGEzYOc4AAAAAElFTkSuQmCC";
        File file = new File("packed" + bits + ".gif");
        if (!check) {
            BufferedImage input = ImageIO.read(new java.io.ByteArrayInputStream(
                    java.util.Base64.getDecoder().decode(png)));
            BufferedImage view = input.getSubimage(1, 0, 9, 1);
            if (!ImageIO.write(view, "GIF", file)) throw new AssertionError(file);
        }
        BufferedImage image = ImageIO.read(file);
        show(image);
        IndexColorModel map = (IndexColorModel) image.getColorModel();
        int hash = 1;
        for (int i = 0; i < map.getMapSize(); i++) hash = 31 * hash + map.getRGB(i);
        System.out.println(bits + " " + map.getPixelSize() + " " + map.getMapSize() + " " + hash);
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        packed(2, args.length > 0);
        packed(4, args.length > 0);
        for (int type : new int[]{12,13,10}) for (int mode : new int[]{-1,0,1,3}) {
            File file = new File("palette" + type + "-" + mode + ".gif");
            if (args.length == 0) write(file, type, mode);
            byte[] bytes = Files.readAllBytes(file.toPath());
            int colors = 2 << (bytes[10] & 7);
            System.out.println(file.getName() + " " + colors + " "
                + Arrays.hashCode(Arrays.copyOfRange(bytes, 13, 13 + colors * 3)));
            BufferedImage decoded = ImageIO.read(file);
            show(decoded);
            IndexColorModel map = (IndexColorModel) decoded.getColorModel();
            int hash = 1;
            for (int i = 0; i < map.getMapSize(); i++) hash = hash * 31 + map.getRGB(i);
            System.out.println(map.getMapSize() + " " + hash + " " + map.getColorSpace().getType());
            if (mode < 0) {
                File copy = new File("copy" + type + ".gif");
                if (args.length == 0 && !ImageIO.write(decoded, "gif", copy)) throw new AssertionError();
                show(ImageIO.read(copy));
            }
            for (int n = 1; n <= 4; n++) {
                read(file, n, 0);
                read(file, n, type == 12 ? 12 : 13);
            }
        }
    }
}
