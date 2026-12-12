import java.util.*;

public class CopiesListProbe {
    static final class Token {
        int calls;
        public int hashCode() { calls++; return -73219; }
        public boolean equals(Object other) { return other instanceof Token; }
    }

    static void large() {
        Token x = new Token();
        for (int n : new int[] {0, 1, 2, 3, 31, 64, 7001, Integer.MAX_VALUE}) {
            List<Token> list = Collections.nCopies(n, x);
            x.calls = 0;
            System.out.println(n + " hash=" + list.hashCode() + " calls=" + x.calls);
            System.out.println(list.contains(x) + " " + list.indexOf(x) + " " + list.lastIndexOf(new Token()));
            System.out.println(list.equals(Collections.nCopies(n, new Token())) + " "
                    + list.equals(Collections.nCopies(n, null)) + " "
                    + list.equals(Collections.nCopies(n ^ 1, x)));
            if (n > 0) {
                List<Token> tail = list.subList(n - 1, n);
                System.out.println((list.get(n - 1) == x) + " " + (tail.get(0) == x) + " " + tail.size());
            }
        }
    }

    static void traversal() {
        for (int n : new int[] {0, 1, 5, Integer.MAX_VALUE}) {
            List<String> list = Collections.nCopies(n, "item");
            Spliterator<String> split = list.spliterator();
            System.out.println(n + " " + split.characteristics() + " " + split.estimateSize()
                    + " split=" + (split.trySplit() != null));
            System.out.println(split.tryAdvance(System.out::println) + " left=" + split.getExactSizeIfKnown());
            System.out.println(list.stream().limit(2).count());
        }
        Collections.nCopies(3, "mapped").stream().forEach(System.out::println);
    }

    static void errors(List<String> list) {
        try { Collections.nCopies(-3, "bad"); } catch (IllegalArgumentException e) { System.out.println(e); }
        try { list.get(-1); } catch (IndexOutOfBoundsException e) { System.out.println(e); }
        try { list.get(list.size()); } catch (IndexOutOfBoundsException e) { System.out.println(e); }
        try { list.subList(-1, 1); } catch (IndexOutOfBoundsException e) { System.out.println(e); }
        try { list.subList(1, 9); } catch (IndexOutOfBoundsException e) { System.out.println(e); }
        try { list.subList(2, 1); } catch (IllegalArgumentException e) { System.out.println(e); }
        try { list.set(0, "x"); } catch (UnsupportedOperationException e) { System.out.println("set"); }
        try { list.add("x"); } catch (UnsupportedOperationException e) { System.out.println("add"); }
        try { list.remove(0); } catch (UnsupportedOperationException e) { System.out.println("remove"); }
        try { list.toArray(new Integer[0]); } catch (ArrayStoreException e) { System.out.println("store"); }
    }

    public static void main(String[] args) {
        large();
        traversal();
        List<String> list = Collections.nCopies(3, "x");
        List<String> empty = list.subList(2, 2);
        System.out.println(list.getClass().getName() + " " + (list instanceof RandomAccess));
        System.out.println(list + " " + empty + " " + empty.hashCode());
        System.out.println(list.equals(Arrays.asList("x", "x", "x")) + " " + list.equals(Arrays.asList("x", "y", "x")));
        String[] dest = {"a", "b", "c", "d", "e"};
        System.out.println((dest == list.toArray(dest)) + " " + Arrays.toString(dest));
        System.out.println(Arrays.toString(list.toArray()) + " " + Arrays.toString(list.toArray(new String[0])));
        List<String> nulls = Collections.nCopies(5, null);
        System.out.println(nulls.contains(null) + " " + nulls.lastIndexOf(null) + " " + nulls.hashCode());
        System.out.println(list.spliterator().characteristics() + " " + list.stream().count()
                + " " + list.parallelStream().isParallel());
        list.forEach(System.out::println);
        errors(list);
    }
}
