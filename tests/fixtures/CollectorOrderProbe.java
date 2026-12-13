import java.util.Collections;
import java.util.Set;
import java.util.function.*;
import java.util.stream.*;

public class CollectorOrderProbe implements Collector<String, StringBuilder, String> {
    final StringBuilder trace = new StringBuilder();
    boolean fail;

    public Supplier<StringBuilder> supplier() {
        trace.append('S');
        return () -> {
            trace.append('s');
            return new StringBuilder();
        };
    }

    public BiConsumer<StringBuilder, String> accumulator() {
        trace.append('A');
        return (b, value) -> {
            trace.append('a').append(value);
            b.append(value);
            if ("!".equals(value)) throw new IllegalStateException();
        };
    }

    public BinaryOperator<StringBuilder> combiner() {
        trace.append('C');
        if (fail) throw new IllegalArgumentException();
        return (a, b) -> { throw new AssertionError("sequential combine"); };
    }

    public Set<Characteristics> characteristics() {
        trace.append('H');
        return Collections.emptySet();
    }

    public Function<StringBuilder, String> finisher() {
        trace.append('F');
        return b -> {
            trace.append('f');
            return b.toString();
        };
    }

    public static void main(String[] args) {
        CollectorOrderProbe collector = new CollectorOrderProbe();
        Stream<String> stream = Stream.of("x", "y");
        collector.fail = true;
        try {
            stream.collect(collector);
        } catch (IllegalArgumentException e) {
            collector.trace.append('/');
        }
        collector.fail = false;
        System.out.println(stream.collect(collector));
        System.out.println(collector.trace);
        System.out.println(Stream.of("a", "b").collect(Collectors.toList()).size());
    }
}
