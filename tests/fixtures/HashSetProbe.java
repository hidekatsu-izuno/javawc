import java.util.Arrays;
import java.util.ConcurrentModificationException;
import java.util.HashSet;
import java.util.Iterator;
import java.util.LinkedHashSet;
import java.util.Spliterator;

public class HashSetProbe {
    static class Key {
        private final int identity;
        private final int hash;
        static int hashes;
        Key(int identity, int hash) { this.identity = identity; this.hash = hash; }
        public int hashCode() { hashes++; return hash; }
        public boolean equals(Object other) {
            return other instanceof Key && identity == ((Key)other).identity;
        }
        public String toString() { return "K" + identity; }
    }

    static void check(boolean condition) {
        if (!condition) throw new AssertionError();
    }

    public static void main(String[] args) {
        HashSet<Key> hash = new HashSet<>(2, 0.5f);
        Key one = new Key(1, 1);
        Key eight = new Key(8, 8);
        check(hash.add(one));
        check(hash.add(eight));
        check(!hash.add(new Key(8, 8)));
        check(hash.add(null));
        check(hash.contains(new Key(1, 1)) && hash.contains(null) && Key.hashes > 0);
        System.out.println(Arrays.toString(hash.toArray()));
        Iterator<Key> cursor = hash.iterator();
        cursor.next();
        cursor.remove();
        check(hash.size() == 2);
        hash.add(new Key(2, 2));
        try {
            cursor.next();
            throw new AssertionError();
        } catch (ConcurrentModificationException expected) {}

        LinkedHashSet<String> linked = new LinkedHashSet<>(0, 0.25f);
        linked.add("eight");
        linked.add(null);
        linked.add("one");
        linked.add("eight");
        check(linked.remove("eight"));
        check(linked.add("eight"));
        System.out.println(Arrays.toString(linked.toArray(new String[0])));
        check(linked.spliterator().hasCharacteristics(Spliterator.ORDERED | Spliterator.DISTINCT));
        HashSet<String> copied = new HashSet<>(linked);
        check(copied.containsAll(linked) && copied.size() == linked.size());
        check(new LinkedHashSet<>(linked).toString().equals(linked.toString()));
        Iterator<String> ordered = linked.iterator();
        check(ordered.next() == null);
        ordered.remove();
        check(!linked.contains(null) && ordered.next().equals("one"));

        try { new HashSet<>(-1); throw new AssertionError(); }
        catch (IllegalArgumentException expected) {}
        try { new LinkedHashSet<>(1, Float.NaN); throw new AssertionError(); }
        catch (IllegalArgumentException expected) {}
        try { new HashSet<String>(null); throw new AssertionError(); }
        catch (NullPointerException expected) {}
        System.out.println("hashed sets");
    }
}
