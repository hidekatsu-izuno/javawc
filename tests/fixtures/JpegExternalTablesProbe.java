import java.awt.image.BufferedImage;
import java.io.File;
import java.nio.file.Files;
import javax.imageio.*;
import javax.imageio.plugins.jpeg.*;
import javax.imageio.stream.*;

public class JpegExternalTablesProbe {
    static final JPEGQTable[] Q = {
        JPEGQTable.K1Luminance.getScaledInstance(1.25f, true),
        JPEGQTable.K2Chrominance.getScaledInstance(1.25f, true)
    };
    static final JPEGQTable[] WIDE = {
        JPEGQTable.K1Luminance.getScaledInstance(4f, false),
        JPEGQTable.K2Chrominance.getScaledInstance(4f, false)
    };
    static final JPEGQTable[] DEFAULT = {JPEGQTable.K1Div2Luminance, JPEGQTable.K2Div2Chrominance};
    static final JPEGHuffmanTable[] DC = {JPEGHuffmanTable.StdDCLuminance, JPEGHuffmanTable.StdDCChrominance};
    static final JPEGHuffmanTable[] AC = {JPEGHuffmanTable.StdACLuminance, JPEGHuffmanTable.StdACChrominance};

    static JPEGHuffmanTable swap(JPEGHuffmanTable original) {
        short[] values = original.getValues();
        short first = values[0];
        values[0] = values[3];
        values[3] = first;
        return new JPEGHuffmanTable(original.getLengths(), values);
    }

    static void test(int mode, boolean readOnly) throws Exception {
        File file = new File("external" + mode + ".jpg");
        boolean custom = mode == 4 || mode == 5 || mode == 8;
        boolean wide = mode >= 5;
        JPEGQTable[] q = wide ? WIDE : Q;
        boolean progressive = mode == 3 || mode == 6 || mode == 10;
        boolean optimize = mode == 2 || mode == 9;
        if (mode >= 7) {
            int[] values = new int[64];
            java.util.Arrays.fill(values, mode == 7 ? 2048 : mode == 8 ? 2049 : 32767);
            q = new JPEGQTable[]{new JPEGQTable(values), new JPEGQTable(values)};
        }
        JPEGHuffmanTable[] dc = custom ? new JPEGHuffmanTable[]{swap(DC[0]), swap(DC[1])} : DC;
        JPEGHuffmanTable[] ac = custom ? new JPEGHuffmanTable[]{swap(AC[0]), swap(AC[1])} : AC;
        if (!readOnly) {
            ImageWriter writer = ImageIO.getImageWritersByFormatName("jpeg").next();
            JPEGImageWriteParam param = (JPEGImageWriteParam)writer.getDefaultWriteParam();
            param.setEncodeTables(q, dc, ac);
            if (mode == 1) {
                param.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
                param.setCompressionQuality(0.75f);
            }
            if (optimize) param.setOptimizeHuffmanTables(true);
            if (progressive) param.setProgressiveMode(ImageWriteParam.MODE_DEFAULT);
            BufferedImage image = new BufferedImage(63, 41, BufferedImage.TYPE_INT_RGB);
            for (int y = 0; y < 41; y++)
                for (int x = 0; x < 63; x++)
                    image.setRGB(x, y, mode < 7 ? (4 * x << 16) | (6 * y << 8) | 96 :
                            mode == 7 || x < 16 ? 0 : x < 32 ? 0xffff00 : x < 48 ? 0x00ffff : 0x000000);
            try (ImageOutputStream out = ImageIO.createImageOutputStream(file)) {
                writer.setOutput(out);
                writer.write(null, new IIOImage(image, null, null), param);
            } finally { writer.dispose(); }
        }
        byte[] data = Files.readAllBytes(file.toPath());
        boolean huffman = false, extended = false;
        for (int i = 1; i < data.length; i++) {
            if (data[i-1] != -1) continue;
            int marker = data[i] & 255;
            if (marker == 219) throw new AssertionError("unexpected DQT");
            if (marker == 193) extended = true;
            if (marker == 196) huffman = true;
        }
        if (extended != (wide && !progressive)) throw new AssertionError("SOF1 " + mode);
        if (huffman != (optimize || progressive)) throw new AssertionError("DHT " + mode);
        ImageReader reader = ImageIO.getImageReadersByFormatName("jpeg").next();
        JPEGImageReadParam param = (JPEGImageReadParam)reader.getDefaultReadParam();
        param.setDecodeTables(mode == 1 ? DEFAULT : q, dc, ac);
        try (ImageInputStream in = ImageIO.createImageInputStream(file)) {
            reader.setInput(in);
            BufferedImage decoded = reader.read(0, param);
            if (decoded.getWidth() != 63 || decoded.getHeight() != 41) throw new AssertionError();
            long error = 0;
            for (int y = 0; y < 41; y++) {
                for (int x = 0; x < 63; x++) {
                    int rgb = decoded.getRGB(x, y);
                    if (mode >= 7) {
                        int expected = mode == 7 ? 0 : 0x808080;
                        if ((rgb & 0xffffff) != expected)
                            throw new AssertionError(mode + " at " + x + "," + y + " = " + rgb);
                        continue;
                    }
                    error += Math.abs((rgb >> 16 & 255) - 4 * x)
                           + Math.abs((rgb >> 8 & 255) - 6 * y) + Math.abs((rgb & 255) - 96);
                }
            }
            if (error > 63 * 41 * 3 * (wide ? 9 : 6)) throw new AssertionError(mode + " error " + error);
            System.out.println("external " + mode);
        } finally { reader.dispose(); }
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        for (int mode = 0; mode <= 10; mode++) test(mode, args.length > 0);
    }
}
