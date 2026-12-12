import java.math.BigDecimal;

public class BigDecimalPowProbe {
    static void test(BigDecimal base, int exponent) {
        try {
            BigDecimal result = base.pow(exponent);
            System.out.println(result + " " + result.scale());
        } catch (ArithmeticException e) {
            System.out.println(e.getMessage());
        }
    }

    public static void main(String[] args) {
        for (String value : new String[]{"0.00", "-2.50", "1E+3", "123456789123456789.001"}) {
            for (int n : new int[]{0, 1, 2, 3, 11, -1, 1000000000}) {
                test(new BigDecimal(value), n);
            }
        }
        test(BigDecimal.ONE, 999999999);
        for (int scale : new int[]{Integer.MIN_VALUE, Integer.MAX_VALUE}) {
            test(BigDecimal.valueOf(1, scale), 2);
            test(BigDecimal.valueOf(0, scale), 2);
        }
    }
}
