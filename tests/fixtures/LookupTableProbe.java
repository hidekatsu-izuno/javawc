import java.awt.image.*;
import java.util.Arrays;

public class LookupTableProbe {
    static class Shift extends LookupTable {
        Shift(int offset, int components) { super(offset, components); }
        public int[] lookupPixel(int[] src, int[] dst) {
            if (dst == null) dst = new int[src.length];
            for (int i = 0; i < src.length; i++) dst[i] = src[i] - getOffset();
            return dst;
        }
    }

    static void apply(LookupTable table, int... samples) {
        int[] result = table.lookupPixel(samples, null);
        if (result == samples || table.lookupPixel(samples, samples) != samples
                || !Arrays.equals(result, samples)) throw new AssertionError();
        System.out.println(table.getNumComponents() + " " + table.getOffset() + " " + Arrays.toString(result));
    }

    static void invalid(Runnable action) {
        try {
            action.run();
            throw new AssertionError();
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
            if (ex instanceof IllegalArgumentException || ex instanceof ArrayIndexOutOfBoundsException)
                System.out.println(ex.getMessage());
        }
    }

    public static void main(String[] args) {
        byte[] row = new byte[]{-1, 2, -128, 4};
        ByteLookupTable bytes = new ByteLookupTable(252, row);
        if (bytes.getTable()[0] != row) throw new AssertionError();
        apply(bytes, 255, 254, 253, 252);
        System.out.println(Arrays.toString(bytes.lookupPixel(new byte[]{-1, -2, -3, -4}, null)));
        byte[][] data = {{1, 2}, {3, 4, 5}, {-1, -2}};
        ByteLookupTable colors = new ByteLookupTable(1, data);
        if (colors.getTable() == data || colors.getTable() != colors.getTable()) throw new AssertionError();
        data[0][0] = 10;
        data[1] = new byte[]{99};
        colors.getTable()[2] = new byte[]{8, 7};
        apply(colors, 1, 3, 2);
        byte[] dest = {0, 0, 0, 77};
        if (colors.lookupPixel(new byte[]{2, 2, 1}, dest) != dest) throw new AssertionError();
        System.out.println(Arrays.toString(dest));

        ShortLookupTable shorts = new ShortLookupTable(65534, new short[]{-32768, -1});
        apply(shorts, -1, 65534, 131071);
        short[] input = {-2, -1};
        if (shorts.lookupPixel(input, input) != input) throw new AssertionError();
        System.out.println(Arrays.toString(input));
        ShortLookupTable multi = new ShortLookupTable(0, new short[][]{{7, -22}, {5, 32767}});
        apply(multi, 1, 1);
        System.out.println(Arrays.toString(multi.lookupPixel(new short[]{1, 0}, null)));
        apply(multi);
        apply(new Shift(8, 2), 9, 10);
        invalid(() -> new Shift(-1, 1));
        invalid(() -> new ByteLookupTable(0, new byte[0]));
        invalid(() -> new ShortLookupTable(0, new short[0][]));
        invalid(() -> new ShortLookupTable(0, (short[])null));
        invalid(() -> new ByteLookupTable(0, new byte[][]{null}));
        invalid(() -> colors.lookupPixel(new int[]{1, 0}, null));
        invalid(() -> colors.lookupPixel(new int[]{3}, null));
        invalid(() -> multi.lookupPixel(new short[]{0, 0, 1}, null));
        invalid(() -> shorts.lookupPixel(new short[]{-1}, new short[0]));
        invalid(() -> bytes.lookupPixel(new int[]{-1}, null));
        invalid(() -> multi.lookupPixel((short[])null, null));
    }
}
