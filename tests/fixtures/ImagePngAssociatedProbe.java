import java.awt.image.BufferedImage;
import java.awt.image.Raster;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.Arrays;
import javax.imageio.*;
import javax.imageio.stream.ImageOutputStream;

// Load a two-channel TIFF to obtain an associated gray-alpha raster.
// This also exercises the original scanline stride of a translated view.
public class ImagePngAssociatedProbe {
    static void tag(DataOutputStream out, int id, int v) throws IOException {
        out.writeShort(id);
        out.writeShort(3);
        out.writeInt(1);
        out.writeShort(v);
        out.writeShort(0);
    }

    static BufferedImage source(int bits, boolean associated) throws IOException {
        ByteArrayOutputStream buf = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(buf);
        out.writeInt(0x4d4d002a);
        out.writeInt(8);
        out.writeShort(11);
        tag(out, 256, 10);
        tag(out, 257, 5);
        out.writeShort(258);
        out.writeShort(3);
        out.writeInt(2);
        out.writeShort(bits);
        out.writeShort(bits);
        tag(out, 259, 1);
        tag(out, 262, 1);
        tag(out, 273, 8 + 2 + 11 * 12 + 4);
        tag(out, 277, 2);
        tag(out, 278, 5);
        tag(out, 279, 100 * bits / 8);
        tag(out, 284, 1);
        tag(out, 338, associated ? 1 : 0);
        out.writeInt(0);
        int max = (1 << bits) - 1;
        int[] alpha = {0, 1, 2, 3, 37, max / 2, max - 1, max};
        for (int i = 0; i < 50; i++) {
            int a = alpha[i % alpha.length];
            int gray = a == 0 ? 0 : (i * 29 + 1) % (a + 1);
            if (bits == 8) {
                out.writeByte(gray);
                out.writeByte(a);
            } else {
                out.writeShort(gray);
                out.writeShort(a);
            }
        }
        BufferedImage src = ImageIO.read(new ByteArrayInputStream(buf.toByteArray()));
        if (associated && !src.isAlphaPremultiplied()) throw new AssertionError("expected associated alpha");
        return src.getSubimage(1, 1, 8, 3);
    }

    static boolean checkFiles;
    static int number;

    static byte[] encode(BufferedImage src, int[] bands, int mode) throws IOException {
        if (mode == -1) {
            ByteArrayOutputStream direct = new ByteArrayOutputStream();
            if (!ImageIO.write(src, "png", direct)) throw new AssertionError("no PNG writer");
            return direct.toByteArray();
        }
        ImageWriter writer = ImageIO.getImageWritersByFormatName("png").next();
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ImageOutputStream out = ImageIO.createImageOutputStream(bytes)) {
            writer.setOutput(out);
            ImageWriteParam param = writer.getDefaultWriteParam();
            param.setProgressiveMode(mode);
            param.setSourceBands(bands);
            writer.write(null, new IIOImage(src, null, null), param);
        } finally {
            writer.dispose();
        }
        return bytes.toByteArray();
    }

    static void write(BufferedImage src, int[] bands, int mode) throws IOException {
        java.nio.file.Path file = Paths.get("case-" + number++ + ".png");
        byte[] png;
        if (checkFiles) {
            png = Files.readAllBytes(file);
        } else {
            png = encode(src, bands, mode);
            Files.write(file, png);
        }
        Raster r = ImageIO.read(new ByteArrayInputStream(png)).getRaster();
        StringBuilder line = new StringBuilder(png[24] + "/" + png[25] + "/" + png[28]);
        for (int y = 0; y < 3; y++)
            for (int x = 0; x < 8; x++)
                for (int b = 0; b < r.getNumBands(); b++)
                    line.append(' ').append(r.getSample(x, y, b));
        System.out.println(line);
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        checkFiles = args.length > 0;
        for (int bits : new int[]{8, 16}) {
            for (boolean associated : new boolean[]{true, false}) {
                BufferedImage src = source(bits, associated);
                System.out.print((associated ? "pre " : "aux ") + bits + " direct ");
                write(src, null, -1);
                for (int mode : new int[]{0, 1}) {
                    for (int[] bands : new int[][]{null, {0, 1}, {1, 0}, {0}, {1}}) {
                        System.out.print((associated ? "pre " : "aux ") + bits + " " + mode
                                + " " + Arrays.toString(bands) + " ");
                        write(src, bands, mode);
                    }
                }
            }
        }
    }
}
