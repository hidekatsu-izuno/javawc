import java.util.Arrays;

public class SimdP2Bench {
    private static final int[] INT_A = new int[262_144];
    private static final int[] INT_B = new int[262_144];
    private static final byte[] BYTE_A = new byte[1_048_576];
    private static final byte[] BYTE_B = new byte[1_048_576];
    private static final double[] D_B = new double[65_536];
    private static final double[] D_C = new double[65_536];
    private static final float[] F_B = new float[131_072];
    private static final float[] F_C = new float[131_072];
    private static final String HAYSTACK;

    static {
        for (int i = 0; i < INT_A.length; i++) {
            INT_A[i] = i * 31 + 17;
            INT_B[i] = INT_A[i];
        }
        INT_B[INT_B.length - 7] ^= 1;
        for (int i = 0; i < BYTE_A.length; i++) {
            BYTE_A[i] = (byte) ((i * 13 + 7) & 0xff);
            BYTE_B[i] = BYTE_A[i];
        }
        for (int i = 0; i < D_B.length; i++) {
            D_B[i] = ((i % 97) - 48) * 0.01;
            D_C[i] = 0.0;
        }
        for (int i = 0; i < F_B.length; i++) {
            F_B[i] = ((i % 89) - 44) * 0.01f;
            F_C[i] = 0.0f;
        }
        StringBuilder sb = new StringBuilder(65536);
        for (int i = 0; i < 65500; i++) {
            sb.append((char) ('a' + (i % 25)));
        }
        sb.append("Z_NEEDLE_END");
        HAYSTACK = sb.toString();
    }

    private static long benchArraysHash() {
        int saved = INT_A[0];
        long sum = 0;
        for (int r = 0; r < 20; r++) {
            INT_A[0] = r;
            sum += Arrays.hashCode(INT_A);
        }
        INT_A[0] = saved;
        return sum;
    }

    private static long benchDaxpy() {
        double[] c = D_C;
        double[] b = D_B;
        Arrays.fill(c, 0.0);
        double alpha = 1.25;
        for (int r = 0; r < 40; r++) {
            for (int j = 0; j < c.length; j++) {
                c[j] += alpha * b[j];
            }
        }
        double s = 0;
        for (int j = 0; j < c.length; j++) s += c[j];
        return Math.round(s * 1000.0);
    }

    private static long benchSaxpy() {
        float[] c = F_C;
        float[] b = F_B;
        Arrays.fill(c, 0.0f);
        float alpha = 1.25f;
        for (int r = 0; r < 40; r++) {
            for (int j = 0; j < c.length; j++) {
                c[j] += alpha * b[j];
            }
        }
        double s = 0;
        for (int j = 0; j < c.length; j++) s += c[j];
        return Math.round(s * 1000.0);
    }

    private static long benchStringIndexOf() {
        long sum = 0;
        for (int r = 0; r < 50; r++) {
            sum += HAYSTACK.indexOf("Z_NEEDLE_END");
            sum += HAYSTACK.indexOf('Z');
        }
        return sum;
    }

    private static long benchArraysEquals() {
        long sum = 0;
        for (int r = 0; r < 40; r++) {
            if (Arrays.equals(BYTE_A, BYTE_B)) sum++;
        }
        return sum;
    }

    private static long benchArraysMismatch() {
        long sum = 0;
        for (int r = 0; r < 40; r++) {
            sum += Arrays.mismatch(INT_A, INT_B);
        }
        return sum;
    }

    private interface Bench { long run(); }

    private static void runOne(String name, Bench b) {
        long expected = 0;
        double[] samples = new double[10];
        for (int i = 0; i < 20; i++) {
            long t0 = System.nanoTime();
            long res = b.run();
            long t1 = System.nanoTime();
            if (i == 0) expected = res;
            else if (res != expected) throw new IllegalStateException(name + ": " + res + " != " + expected);
            if (i >= 10) samples[i - 10] = (t1 - t0) / 1_000_000.0;
        }
        Arrays.sort(samples);
        double median = (samples[4] + samples[5]) / 2.0;
        System.out.printf("SIMD\t%s\t%.3f\t%d%n", name, median, expected);
    }

    public static void main(String[] args) {
        runOne("arrays_hash", SimdP2Bench::benchArraysHash);
        runOne("daxpy_64k", SimdP2Bench::benchDaxpy);
        runOne("saxpy_128k", SimdP2Bench::benchSaxpy);
        runOne("string_indexOf", SimdP2Bench::benchStringIndexOf);
        runOne("arrays_equals", SimdP2Bench::benchArraysEquals);
        runOne("arrays_mismatch", SimdP2Bench::benchArraysMismatch);
    }
}
