import java.math.BigDecimal;
import java.math.RoundingMode;

public class DecimalSumProbe {
    static void check(BigDecimal a, BigDecimal b) {
        BigDecimal sum = a.add(b);
        BigDecimal difference = a.subtract(b);
        System.out.println(sum.unscaledValue() + "@" + sum.scale() + " "
                + difference.unscaledValue() + "@" + difference.scale() + " "
                + a.compareTo(b) + " " + a + " " + b);
    }

    static int effects;
    static int scale(int value) {
        effects++;
        return value;
    }

    static void immediate(long x, int s) {
        BigDecimal local = BigDecimal.valueOf(x, scale(s));
        System.out.println(local.signum());
        System.out.println(BigDecimal.valueOf(x, scale(s)).scale());
        System.out.println(BigDecimal.valueOf(x).scale());
        System.out.println(BigDecimal.valueOf(x).signum());
        System.out.println(BigDecimal.valueOf(x).longValueExact());
        System.out.println(BigDecimal.valueOf(x).longValue());
        System.out.println(BigDecimal.valueOf(x).intValue());
        System.out.println(Float.floatToRawIntBits(BigDecimal.valueOf(x).floatValue()));
        System.out.println(Double.doubleToRawLongBits(BigDecimal.valueOf(x).doubleValue()));
        System.out.println(effects);
    }

    static long sum(int[] cents) {
        BigDecimal total = BigDecimal.valueOf(0, 2);
        for (int i = 0; i < cents.length; i++)
            total = total.add(BigDecimal.valueOf(cents[i], 2));
        return total.scaleByPowerOfTen(2).longValueExact();
    }

    static long sumWide(long[] cents) {
        BigDecimal total = BigDecimal.valueOf(0, 2);
        for (int i = 0; i < cents.length; i++)
            total = total.add(BigDecimal.valueOf(cents[i], 2));
        return total.scaleByPowerOfTen(2).longValueExact();
    }

    static long subtractWide(long[] amounts) {
        BigDecimal total = BigDecimal.valueOf(0, -1);
        for (int i = 0; i < amounts.length; i++)
            total = total.subtract(BigDecimal.valueOf(amounts[i], -1));
        return total.scaleByPowerOfTen(-1).longValueExact();
    }

    static long subtract(int[] items) {
        BigDecimal total = BigDecimal.valueOf(0, 3);
        for (int i = 0; i < items.length; i++)
            total = total.subtract(BigDecimal.valueOf(items[i], 3));
        return total.scaleByPowerOfTen(3).longValueExact();
    }

    static void failure(RuntimeException e) {
        System.out.println(e.getClass().getName());
        if (e instanceof ArithmeticException) System.out.println(e.getMessage());
        for (StackTraceElement frame : e.getStackTrace()) {
            System.out.println(frame.getClassName() + "." + frame.getMethodName());
            if (frame.getClassName().equals("DecimalSumProbe")) {
                System.out.println(frame.getLineNumber());
                break;
            }
        }
    }

    static void wide(long[] items) {
        try {
            System.out.println(sumWide(items));
        } catch (ArithmeticException | NullPointerException e) {
            failure(e);
        }
        try {
            System.out.println(subtractWide(items));
        } catch (ArithmeticException | NullPointerException e) {
            failure(e);
        }
    }

    static long negativeScale(int[] amounts) {
        BigDecimal total = BigDecimal.valueOf(0, -3);
        for (int i = 0; i < amounts.length; i++)
            total = total.add(BigDecimal.valueOf(amounts[i], -3));
        return total.scaleByPowerOfTen(-3).longValueExact();
    }

    static long mixedScale(int[] amounts) {
        BigDecimal total = BigDecimal.valueOf(0, 2);
        for (int i = 0; i < amounts.length; i++)
            total = total.add(BigDecimal.valueOf(amounts[i], 1));
        return total.scaleByPowerOfTen(2).longValueExact();
    }

    static long tax(int[] cents) {
        BigDecimal total = BigDecimal.valueOf(0, 2);
        for (int i = 0; i < cents.length; i++)
            total = total.add(BigDecimal.valueOf(cents[i], 2)
                    .multiply(BigDecimal.valueOf(107L, 2))
                    .setScale(2, RoundingMode.HALF_EVEN));
        return total.scaleByPowerOfTen(2).longValueExact();
    }

    static long negativeRate(int[] cents) {
        BigDecimal total = BigDecimal.valueOf(0, 2);
        for (int i = 0; i < cents.length; i++)
            total = total.add(BigDecimal.valueOf(cents[i], 2)
                    .multiply(BigDecimal.valueOf(-15L, 1))
                    .setScale(2, RoundingMode.HALF_EVEN));
        return total.scaleByPowerOfTen(2).longValueExact();
    }

    static long bound(int[] cents) {
        BigDecimal total = BigDecimal.valueOf(0, 2);
        for (int i = 0; i < cents.length; i++)
            total = total.add(BigDecimal.valueOf(cents[i], 2)
                    .multiply(BigDecimal.valueOf(2000000000L, 9))
                    .setScale(2, RoundingMode.HALF_EVEN));
        return total.scaleByPowerOfTen(2).longValueExact();
    }

    static long large(int[] cents) {
        BigDecimal total = BigDecimal.valueOf(0, 2);
        for (int i = 0; i < cents.length; i++)
            total = total.add(BigDecimal.valueOf(cents[i], 2)
                    .multiply(BigDecimal.valueOf(3000000000L, 9))
                    .setScale(2, RoundingMode.HALF_EVEN));
        return total.scaleByPowerOfTen(2).longValueExact();
    }

    static long halfUp(int[] cents) {
        BigDecimal total = BigDecimal.valueOf(0, 2);
        for (int i = 0; i < cents.length; i++)
            total = total.add(BigDecimal.valueOf(cents[i], 2)
                    .multiply(BigDecimal.valueOf(107L, 2))
                    .setScale(2, RoundingMode.HALF_UP));
        return total.scaleByPowerOfTen(2).longValueExact();
    }

    static long halfDown(int[] cents) {
        BigDecimal total = BigDecimal.valueOf(0, 2);
        for (int i = 0; i < cents.length; i++)
            total = total.add(BigDecimal.valueOf(cents[i], 2)
                    .multiply(BigDecimal.valueOf(107L, 2))
                    .setScale(2, RoundingMode.HALF_DOWN));
        return total.scaleByPowerOfTen(2).longValueExact();
    }

    static long up(int[] cents) {
        BigDecimal total = BigDecimal.valueOf(0, 2);
        for (int i = 0; i < cents.length; i++)
            total = total.add(BigDecimal.valueOf(cents[i], 2)
                    .multiply(BigDecimal.valueOf(107L, 2))
                    .setScale(2, RoundingMode.UP));
        return total.scaleByPowerOfTen(2).longValueExact();
    }

    static long down(int[] cents) {
        BigDecimal total = BigDecimal.valueOf(0, 2);
        for (int i = 0; i < cents.length; i++)
            total = total.add(BigDecimal.valueOf(cents[i], 2)
                    .multiply(BigDecimal.valueOf(107L, 2))
                    .setScale(2, RoundingMode.DOWN));
        return total.scaleByPowerOfTen(2).longValueExact();
    }

    static long ceiling(int[] cents) {
        BigDecimal total = BigDecimal.valueOf(0, 2);
        for (int i = 0; i < cents.length; i++)
            total = total.add(BigDecimal.valueOf(cents[i], 2)
                    .multiply(BigDecimal.valueOf(107L, 2))
                    .setScale(2, RoundingMode.CEILING));
        return total.scaleByPowerOfTen(2).longValueExact();
    }

    static long floor(int[] cents) {
        BigDecimal total = BigDecimal.valueOf(0, 2);
        for (int i = 0; i < cents.length; i++)
            total = total.add(BigDecimal.valueOf(cents[i], 2)
                    .multiply(BigDecimal.valueOf(107L, 2))
                    .setScale(2, RoundingMode.FLOOR));
        return total.scaleByPowerOfTen(2).longValueExact();
    }

    static long exactRate(int[] cents) {
        BigDecimal total = BigDecimal.valueOf(0, 2);
        for (int i = 0; i < cents.length; i++)
            total = total.add(BigDecimal.valueOf(cents[i], 2)
                    .multiply(BigDecimal.valueOf(107L, 2))
                    .setScale(2, RoundingMode.UNNECESSARY));
        return total.scaleByPowerOfTen(2).longValueExact();
    }

    public static void main(String[] args) {
        int[] items = {Integer.MIN_VALUE, Integer.MIN_VALUE, 1, -42};
        System.out.println(tax(new int[0]));
        System.out.println(tax(new int[]{50, 50}));
        System.out.println(exactRate(new int[]{100, -200}));
        try {
            System.out.println(exactRate(new int[]{100, -1, 1}));
            throw new AssertionError("rounding required");
        } catch (ArithmeticException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(bound(items));
        System.out.println(large(items));
        for (int x : new int[]{0, 1, 2, 3, 49, 50, 51, 100, -100, 149, 150, 151,
                -1, -2, -3, -49, -50, -51, -149, -150, -151, Integer.MIN_VALUE, Integer.MAX_VALUE}) {
            int[] row = {x};
            System.out.println(tax(row) + " " + negativeRate(row) + " " + halfUp(row)
                     + " " + halfDown(row) + " " + up(row) + " " + down(row) + " " + ceiling(row) + " " + floor(row));
        }
        System.out.println(sum(items));
        System.out.println(subtract(items));
        wide(null);
        wide(new long[0]);
        wide(new long[]{Long.MAX_VALUE, 1, 2, -4, -6});
        wide(new long[]{Long.MIN_VALUE, -1, Long.MAX_VALUE, 2, 35});
        long[] boundary = {Long.MIN_VALUE, Long.MIN_VALUE + 1, -1, 0, 1, Long.MAX_VALUE - 1, Long.MAX_VALUE};
        for (long a : boundary)
            for (long b : boundary)
                for (long c : boundary)
                    wide(new long[]{a, b, c});
        System.out.println(sum(new int[]{Integer.MAX_VALUE, Integer.MAX_VALUE}));
        System.out.println(sum(new int[0]));
        System.out.println(negativeScale(items));
        System.out.println(mixedScale(items));
        try {
            System.out.println(sum(null));
        } catch (NullPointerException e) {
            System.out.println(e.getStackTrace()[0].getLineNumber());
        }
        immediate(Long.MIN_VALUE, Integer.MIN_VALUE);
        immediate(Long.MAX_VALUE, Integer.MAX_VALUE);
        immediate((1L << 62) + (1L << 38) + 1, 0);
        immediate(-((1L << 53) + 3), 0);
        immediate(0, -2);
        immediate(-1, 2);
        immediate(1, 0);
        try {
            System.out.println(BigDecimal.valueOf(123L, 2).longValueExact());
        } catch (ArithmeticException expected) {
            System.out.println("rounding");
        }
        BigDecimal[] values = {
            new BigDecimal("922337203685477580812345.00"),
            BigDecimal.valueOf(Long.MAX_VALUE, 2),
            BigDecimal.valueOf(Long.MIN_VALUE, 2),
            BigDecimal.valueOf(-10, 2),
            BigDecimal.valueOf(-1, 1),
            BigDecimal.valueOf(123, -3),
            BigDecimal.valueOf(0, -3),
            BigDecimal.valueOf(0, 2)
        };
        for (BigDecimal a : values) {
            for (BigDecimal b : values) check(a, b);
        }
    }
}
