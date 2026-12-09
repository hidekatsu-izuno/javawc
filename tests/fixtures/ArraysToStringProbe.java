import java.util.Arrays;

public class ArraysToStringProbe {
    private static int calls;

    static class Element {
        public String toString() {
            calls++;
            return "element " + calls;
        }
    }

    public static void main(String[] args) {
        Element item = new Element();
        System.out.println(Arrays.toString(new Element[] { item, null, item }));
        System.out.println(calls);
        System.out.println(Arrays.toString((Object[]) null));
        System.out.println(Arrays.toString(new Object[0]));
        System.out.println(Arrays.toString((long[]) null));
        System.out.println(Arrays.toString(new long[0]));
        System.out.println(Arrays.toString(new boolean[] { false, true }));
        System.out.println(Arrays.toString(new byte[] { Byte.MIN_VALUE, Byte.MAX_VALUE }));
        System.out.println(Arrays.toString(new short[] { Short.MIN_VALUE, Short.MAX_VALUE }));
        System.out.println(Arrays.toString(new char[] { 'λ', '界' }));
        System.out.println(Arrays.toString(new int[] { Integer.MIN_VALUE, Integer.MAX_VALUE }));
        System.out.println(Arrays.toString(new long[] { Long.MIN_VALUE, Long.MAX_VALUE }));
        System.out.println(Arrays.toString(new float[] { Float.NaN, Float.POSITIVE_INFINITY, -0.0f }));
        System.out.println(Arrays.toString(new double[] { Double.NaN, Double.NEGATIVE_INFINITY, -0.0 }));
    }
}
