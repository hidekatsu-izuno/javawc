import java.util.Arrays;
import javax.imageio.plugins.jpeg.JPEGQTable;
import javax.imageio.plugins.jpeg.JPEGHuffmanTable;
import static javax.imageio.plugins.jpeg.JPEGQTable.*;
import static javax.imageio.plugins.jpeg.JPEGHuffmanTable.*;

public class JpegTablesProbe {
    static void quantization(JPEGQTable table) {
        int[] copy = table.getTable();
        JPEGQTable other = new JPEGQTable(copy);
        copy[0] = 999;
        System.out.println(table != other && Arrays.equals(table.getTable(), other.getTable()));
        System.out.println(table);
    }

    static void huffman(JPEGHuffmanTable table) {
        short[] lengths = table.getLengths();
        short[] values = table.getValues();
        JPEGHuffmanTable other = new JPEGHuffmanTable(lengths, values);
        lengths[0] = -1;
        values[0] = -2;
        System.out.println(Arrays.equals(table.getLengths(), other.getLengths()));
        System.out.println(Arrays.equals(table.getValues(), other.getValues()));
        System.out.println(table);
    }

    static void quantizationError(int[] data) {
        try {
            new JPEGQTable(data);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }

    static void tryHuffman(short[] lengths, short[] values) {
        try {
            System.out.println(new JPEGHuffmanTable(lengths, values));
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(JPEGQTable.class.getField("K1Luminance").get(null) == K1Luminance);
        System.out.println(JPEGHuffmanTable.class.getField("StdACChrominance").get(null) == StdACChrominance);
        quantization(K1Luminance);
        quantization(K1Div2Luminance);
        quantization(K2Chrominance);
        quantization(K2Div2Chrominance);
        int[] ints = K1Luminance.getTable();
        ints[0] = -42;
        ints[1] = 0;
        ints[2] = Integer.MAX_VALUE;
        ints[3] = Integer.MIN_VALUE;
        JPEGQTable q = new JPEGQTable(ints);
        for (float factor : new float[]{0.5f, -0.2f, 20f, Float.NaN, Float.POSITIVE_INFINITY}) {
            System.out.println(Arrays.toString(q.getScaledInstance(factor, true).getTable()));
            System.out.println(Arrays.toString(q.getScaledInstance(factor, false).getTable()));
        }
        System.out.println(Arrays.toString(q.getTable()));
        quantizationError(null);
        quantizationError(new int[63]);
        quantizationError(new int[65]);
        huffman(StdDCLuminance);
        huffman(StdDCChrominance);
        huffman(StdACLuminance);
        huffman(StdACChrominance);
        tryHuffman(null, new short[]{1});
        tryHuffman(new short[]{1}, null);
        tryHuffman(new short[]{1}, new short[0]);
        tryHuffman(new short[0], new short[]{1});
        tryHuffman(new short[17], new short[]{1});
        tryHuffman(new short[]{257}, new short[257]);
        tryHuffman(new short[]{1, -1}, new short[]{1});
        tryHuffman(new short[]{2}, new short[]{1, -1});
        tryHuffman(new short[]{1, 2}, new short[]{1});
        tryHuffman(new short[]{3}, new short[]{0, 255, 32767});
        short[] counts = new short[16];
        counts[15] = 256;
        tryHuffman(counts, new short[256]);
        System.setProperty("line.separator", "|");
        System.out.println(K1Luminance.toString() + StdDCLuminance.toString());
    }
}
