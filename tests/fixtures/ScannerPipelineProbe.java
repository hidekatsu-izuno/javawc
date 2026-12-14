import java.io.Closeable;
import java.nio.CharBuffer;
import java.util.ConcurrentModificationException;
import java.util.Iterator;
import java.util.Scanner;
import java.util.Spliterator;
import java.util.regex.MatchResult;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public class ScannerPipelineProbe {
    static class Pieces implements Readable, Closeable {
        String[] chunks;
        int reads;
        int closes;
        Pieces(String... input) { chunks = input; }
        public int read(CharBuffer out) {
            int n = reads++;
            if (n >= chunks.length) return -1;
            out.put(chunks[n]);
            return chunks[n].length();
        }
        public void close() { closes++; }
    }

    static void closed(Scanner scanner) {
        try {
            scanner.hasNext();
            throw new AssertionError("still open");
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
    }

    static void tokens() {
        Pieces chunks = new Pieces("one ", "two ", "three ", "four");
        Scanner scanner = new Scanner(chunks);
        Stream<String> tokens = scanner.tokens();
        System.out.println(tokens.isParallel() + "/" + chunks.reads);
        System.out.println(tokens.limit(2).collect(Collectors.joining(",")) + "/" + chunks.reads);
        System.out.println(scanner.next() + "/" + chunks.closes);
        tokens.close();
        tokens.close();
        System.out.println(chunks.closes);
        closed(scanner);
        Scanner late = new Scanner("one,two,,three");
        Stream<String> sequence = late.tokens();
        late.useDelimiter(",");
        System.out.println(sequence.collect(Collectors.joining("|")));
        Scanner changed = new Scanner("a b c");
        Iterator<String> iterator = changed.tokens().iterator();
        System.out.println(iterator.hasNext() + "/" + iterator.next() + "/" + changed.next());
        try {
            iterator.next();
            throw new AssertionError("missing concurrent modification");
        } catch (ConcurrentModificationException expected) {
            System.out.println("modified");
        }
    }

    static void findAll() {
        Pieces source = new Pieces("a=1", "2 b=", "34 c=5", "6 tail");
        Scanner scanner = new Scanner(source);
        Stream<MatchResult> stream = scanner.findAll(Pattern.compile("([a-z])=(\\d+)"));
        System.out.println(source.reads);
        Iterator<MatchResult> results = stream.iterator();
        MatchResult a = results.next();
        System.out.println(a.group() + "/" + source.reads + "/" + a.start() + "/" + a.end());
        MatchResult b = results.next();
        System.out.println(b.group(2) + "/" + a.group(2) + "/" + b.start());
        System.out.println(results.next().group(2) + "/" + results.hasNext());
        System.out.println(scanner.next());
        stream.close();
        System.out.println(source.closes);
        closed(scanner);

        Scanner first = new Scanner("start=123 end=456");
        System.out.println(first.findAll("[0-9]+").findFirst().get().group() + "/" + first.next());
        System.out.println(new Scanner("ab").findAll("").map(m -> String.valueOf(m.start())).collect(Collectors.joining(",")));
        System.out.println(new Scanner("ab ca").findAll("(?=a)").map(m -> String.valueOf(m.start())).collect(Collectors.joining(",")));
        System.out.println(new Scanner("a1 b2 c3").findAll("\\d").map(MatchResult::group).collect(Collectors.joining(",")));
        Scanner changed = new Scanner("a1 b2");
        Iterator<MatchResult> it = changed.findAll("\\d").iterator();
        System.out.println(it.next().group());
        changed.useDelimiter(":");
        try {
            it.hasNext();
            throw new AssertionError("missing concurrent modification");
        } catch (ConcurrentModificationException expected) {
            System.out.println("modified");
        }
    }

    static void split() {
        Scanner s = new Scanner("red green blue");
        Spliterator<String> source = s.tokens().spliterator();
        System.out.println(source.characteristics() + "/" + source.estimateSize());
        Spliterator<String> prefix = source.trySplit();
        StringBuilder values = new StringBuilder();
        if (prefix != null) prefix.forEachRemaining(word -> values.append(word));
        source.forEachRemaining(word -> values.append(word));
        System.out.println((prefix != null) + "/" + values);
        Scanner changed = new Scanner("one two three");
        try {
            changed.tokens().spliterator().tryAdvance(word -> changed.next());
            throw new AssertionError("missing modification inside callback");
        } catch (ConcurrentModificationException expected) {
            System.out.println("callback");
        }
    }

    static void errors() {
        Scanner scanner = new Scanner("");
        try { scanner.findAll((Pattern)null); }
        catch (NullPointerException expected) { System.out.println("null"); }
        System.out.println(scanner.tokens().count());
        scanner.close();
        try { scanner.tokens(); }
        catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        try { scanner.findAll("x"); }
        catch (IllegalStateException e) { System.out.println(e.getMessage()); }
    }

    public static void main(String[] args) {
        tokens();
        findAll();
        split();
        errors();
    }
}
