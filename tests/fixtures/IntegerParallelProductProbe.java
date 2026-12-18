import java.math.BigInteger;

public class IntegerParallelProductProbe {
    public static void main(String[] args) {
        for (int shift : new int[]{0, 1, 31, 128, 4096, 16384}) {
            BigInteger x = BigInteger.ONE.shiftLeft(shift).subtract(BigInteger.ONE);
            for (BigInteger y : new BigInteger[]{BigInteger.ZERO, BigInteger.TEN, x, x.negate()}) {
                BigInteger product = x.parallelMultiply(y);
                System.out.println(product.equals(x.multiply(y)) + " " + product.bitLength() + " " + product.hashCode());
            }
        }
    }
}
