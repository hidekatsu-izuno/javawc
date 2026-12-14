import java.math.BigDecimal;
import java.math.BigInteger;

// Keep this archive free of big-number constructors and static constants.
// Either can independently make a factory result reachable for dispatch.
public final class NumberFactoryDispatchProbe {
    private static void inspect(Number number) {
        System.out.println(number.intValue());
        System.out.println(number);
    }

    public static void main(String[] args) {
        inspect(BigInteger.valueOf(23L));
        inspect(BigDecimal.valueOf(-23.25));
    }
}
