import java.util.OptionalLong;
import java.util.stream.LongStream;

public class OptionalLongProbe {
    public static void main(String[] args) {
        OptionalLong present = OptionalLong.of(Long.MAX_VALUE);
        OptionalLong absent = OptionalLong.empty();
        present.ifPresent(value -> System.out.println(value));
        System.out.println(present + " " + absent + " " + present.isPresent()
                + " " + present.getAsLong() + " " + absent.orElseGet(() -> -7)
                + " " + present.hashCode() + " " + absent.equals(OptionalLong.empty()));
        long[] visits = {0};
        System.out.println("Java 8 count " + LongStream.range(1, 6)
                .peek(value -> ++visits[0]).count() + " " + visits[0]);
        System.out.println("Java 8 sum " + LongStream.iterate(1, value -> value + 3)
                .map(value -> value * 2).limit(4).reduce(0, Long::sum));
        System.out.println("Java 8 average " + LongStream.of(5, 10, 9).average()
                + " " + LongStream.empty().average().orElse(-1.0));
        System.out.println("Java 8 statistics " + LongStream.of(Long.MAX_VALUE, 2).summaryStatistics());
    }
}
