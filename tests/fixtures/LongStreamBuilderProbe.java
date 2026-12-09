import java.util.Arrays;
import java.util.Spliterator;
import java.util.function.LongConsumer;
import java.util.stream.LongStream;

public class LongStreamBuilderProbe {
    private static final class Accumulator implements LongStream.Builder {
        private long sum;

        public void accept(long value) { sum += value; }
        public LongStream build() { return LongStream.of(sum); }
    }

    public static void main(String[] args) {
        Spliterator.OfLong empty = LongStream.builder().build().spliterator();
        System.out.println("empty " + empty.getExactSizeIfKnown() + " " + empty.characteristics());

        LongStream.Builder singleton = LongStream.builder();
        LongConsumer append = singleton;
        append.accept(Long.MIN_VALUE);
        Spliterator.OfLong single = singleton.build().spliterator();
        System.out.println("single " + single.getExactSizeIfKnown() + " " + single.characteristics());
        single.tryAdvance((long value) -> System.out.println(value));
        System.out.println("single size " + single.estimateSize());

        LongStream.Builder builder = LongStream.builder();
        System.out.println("same builder " + (builder.add(Long.MAX_VALUE) == builder));
        for (long value = 0; value < 128; value++) {
            builder.accept(value);
        }
        Spliterator.OfLong values = builder.build().spliterator();
        System.out.println("before split " + values.getExactSizeIfKnown() + " " + values.characteristics());
        Spliterator.OfLong prefix = values.trySplit();
        System.out.println("characteristics " + prefix.characteristics() + " " + values.characteristics());
        long[] index = {-1};
        LongConsumer verify = value -> {
            if (value != (index[0] < 0 ? Long.MAX_VALUE : index[0])) {
                throw new IllegalStateException("element order at " + index[0]);
            }
            index[0]++;
        };
        prefix.forEachRemaining(verify);
        values.forEachRemaining(verify);
        System.out.println("last position " + index[0]);

        try {
            builder.accept(99);
            throw new AssertionError("accept succeeded after build");
        } catch (IllegalStateException expected) {
            System.out.println("sealed accept");
        }
        try {
            builder.build();
            throw new AssertionError("second build succeeded");
        } catch (IllegalStateException expected) {
            System.out.println("sealed build");
        }
        LongStream.Builder custom = new Accumulator();
        System.out.println("custom add " + (custom.add(4) == custom) + " " + custom.add(-9).build().sum());
        System.out.println("array snapshot " + Arrays.toString(LongStream.builder()
                .add(5).add(-1).add(Long.MIN_VALUE).add(Long.MAX_VALUE).build().toArray()));
    }
}
