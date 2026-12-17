import java.util.Arrays;
import java.util.OptionalDouble;
import java.util.OptionalInt;
import java.util.OptionalLong;
import java.util.stream.Stream;

public class PrimitiveOptionalStreamProbe {
    public static void main(String[] args) {
        System.out.println(OptionalInt.empty().stream().count());
        System.out.println(OptionalDouble.empty().stream().findFirst());
        System.out.println(OptionalLong.empty().stream().sum());
        for (int i : new int[]{Integer.MIN_VALUE, -1, 0, Integer.MAX_VALUE}) {
            OptionalInt value = OptionalInt.of(i);
            var source = value.stream();
            System.out.println(source.isParallel() + "/" + source.findFirst().getAsInt());
            System.out.println(value.stream().spliterator().getExactSizeIfKnown());
            try {
                source.count();
            } catch (IllegalStateException e) {
                System.out.println("consumed");
            }
        }
        for (double d : new double[]{-0.0, 0.0, Double.MIN_VALUE, Double.NEGATIVE_INFINITY,
                Double.POSITIVE_INFINITY, Double.longBitsToDouble(0x7ff800000000002aL)}) {
            OptionalDouble value = OptionalDouble.of(d);
            System.out.println(Double.doubleToRawLongBits(value.stream().toArray()[0]));
            System.out.println(value.stream().spliterator().characteristics());
        }
        System.out.println(Arrays.toString(Stream.of(OptionalInt.empty(), OptionalInt.of(5),
                OptionalInt.of(-9)).flatMapToInt(OptionalInt::stream).toArray()));
        System.out.println(Arrays.toString(Stream.of(OptionalDouble.of(-1.25),
                OptionalDouble.empty()).flatMapToDouble(OptionalDouble::stream).toArray()));
        System.out.println(OptionalLong.of(Long.MIN_VALUE).stream().sum());
    }
}
