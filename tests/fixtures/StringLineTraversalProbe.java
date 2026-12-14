import java.util.Iterator;
import java.util.Spliterator;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;

public class StringLineTraversalProbe {
    private static void line(String s) {
        System.out.println(s.length() + ":" + s.hashCode() + ":" + (s == ""));
    }

    private static void walk(Spliterator<String> it) {
        System.out.println(it.characteristics() + ":" + it.estimateSize() + ":" + it.getExactSizeIfKnown());
        Spliterator<String> left = it.trySplit();
        if (left != null) {
            walk(left);
            walk(it);
        } else {
            while (it.tryAdvance(StringLineTraversalProbe::line))
                System.out.println(it.estimateSize());
        }
    }

    public static void main(String[] args) {
        for (String s : new String[]{"", "a", "\n", "\r", "\r\n", "\n\r\n\r",
                "a\rb\r\nc\n\nend", "a\nb\nc\nd\ne\nf\ng\n", "a\r\nb\r\nc\r\n",
                "あ\n😀\r\n\ud800\r\udc00\n", "\u0085\u2028\u2029\t\0", "a\n\n\n"}) {
            System.out.println(s.lines().count());
            walk(s.lines().spliterator());
            Iterator<String> it = s.lines().iterator();
            while (it.hasNext() && it.hasNext()) line(it.next());
            System.out.println(s.lines().skip(1).limit(2).count());
            System.out.println(s.lines().parallel().count());
        }
        Spliterator<String> it = "one\rtwo\r\nthree\nfour\nend".lines().spliterator();
        try {
            it.tryAdvance(x -> { throw new IllegalArgumentException(); });
        } catch (IllegalArgumentException expected) {
            System.out.println(it.estimateSize());
        }
        walk(it);
        try { it.tryAdvance(null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        try { it.forEachRemaining(null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        try { it.getComparator(); }
        catch (IllegalStateException e) { System.out.println("unsorted"); }
        Spliterator<String> tail = "x\r\ny\nz\r".lines().spliterator();
        tail.tryAdvance(StringLineTraversalProbe::line);
        tail.forEachRemaining(StringLineTraversalProbe::line);
        System.out.println(tail.estimateSize());
        Spliterator<String> source = "a\r\nb\nc\rd".lines().spliterator();
        source.tryAdvance(StringLineTraversalProbe::line);
        System.out.println(StreamSupport.stream(source, false).count());
        System.out.println(source.estimateSize() + ":" + source.tryAdvance(StringLineTraversalProbe::line));
        StringBuilder seen = new StringBuilder();
        System.out.println("ab\nx\n\n".lines().peek(seen::append).filter(s -> s.length() > 0).count());
        System.out.println(seen);
        String whole = "hello";
        System.out.println(whole == whole.lines().findFirst().get());
        Stream<String> stream = "first\nsecond\nthird".lines();
        System.out.println(stream.findFirst().get());
        try { stream.count(); }
        catch (IllegalStateException expected) { System.out.println("consumed"); }
    }
}
