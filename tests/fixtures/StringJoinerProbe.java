import java.util.Arrays;
import java.util.StringJoiner;
import java.util.stream.Collector;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public class StringJoinerProbe {
    static class Sequence implements CharSequence {
        public int length() { return 2; }
        public char charAt(int index) { return "日λ".charAt(index); }
        public CharSequence subSequence(int from, int to) { return "日λ".substring(from, to); }
        public String toString() { return "別"; }
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    public static void main(String[] args) {
        StringBuilder delimiter = new StringBuilder("|");
        StringBuilder prefix = new StringBuilder("[");
        StringJoiner joiner = new StringJoiner(delimiter, prefix, "]");
        delimiter.append("?");
        prefix.append("?");
        System.out.println(joiner + " " + joiner.length());
        joiner.setEmptyValue(new StringBuilder("empty"));
        System.out.println(joiner + " " + joiner.length());
        joiner.merge(new StringJoiner("/").setEmptyValue("ignored"));
        System.out.println(joiner + " " + joiner.length());
        joiner.add("");
        System.out.println(joiner + " " + joiner.length());
        joiner.add(null).add(new Sequence());
        System.out.println(joiner + " " + joiner.length());
        StringJoiner other = new StringJoiner("/", "{", "}").add("a").add("b");
        System.out.println(joiner.merge(other));
        System.out.println(other.add("c"));
        System.out.println(joiner.merge(joiner));
        System.out.println(joiner.length());

        CharSequence sequence = new Sequence();
        System.out.println(String.join("+", sequence, "", null));
        System.out.println(String.join("+", Arrays.asList(sequence, "+", null)));
        System.out.println(Stream.of(sequence, "A", null).collect(Collectors.joining()));
        System.out.println(Stream.of(sequence, "A", null).collect(Collectors.joining("?")));
        System.out.println(Stream.of(sequence, "A", null).collect(Collectors.joining("?", "<", ">")));
        System.out.println(Stream.<CharSequence>empty().collect(Collectors.joining("?", "<", ">")));

        Collector simple = Collectors.joining();
        System.out.println(simple.supplier().get().getClass().getName());
        StringBuilder separator = new StringBuilder("--");
        Collector collector = Collectors.joining(separator, "(", ")");
        separator.append("-");
        Object left = collector.supplier().get();
        Object right = collector.supplier().get();
        System.out.println(left.getClass().getName());
        collector.accumulator().accept(left, "l");
        collector.accumulator().accept(right, "r");
        collector.accumulator().accept(right, "s");
        System.out.println(collector.combiner().apply(left, right) == left);
        System.out.println(collector.finisher().apply(left));
        System.out.println(collector.finisher().apply(right));
        System.out.println(collector.characteristics().size());
        try {
            Collectors.joining(null).supplier().get();
        } catch (NullPointerException ex) {
            System.out.println(ex.getMessage());
        }
        try {
            collector.accumulator().accept(left, 42);
        } catch (ClassCastException ex) {
            System.out.println("ClassCastException");
        }
    }
}
