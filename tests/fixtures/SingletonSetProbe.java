import java.io.Serializable;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashSet;
import java.util.Iterator;
import java.util.ListIterator;
import java.util.Set;
import java.util.Spliterator;

public class SingletonSetProbe {
    static class Key {
        int calls;
        public boolean equals(Object other) { calls++; return false; }
        public int hashCode() { return 19; }
    }

    public static void main(String[] args) {
        Set<String> set = Collections.singleton("java");
        Set<String> nullable = Collections.singleton(null);
        System.out.println(set.getClass().getName());
        System.out.println(set instanceof Serializable);
        System.out.println(set.size() + " " + set.isEmpty() + " " + set.contains(new String("java")));
        System.out.println(nullable.size() + " " + nullable.contains(null) + " " + nullable.contains("java"));
        System.out.println(nullable.hashCode());
        System.out.println(set.equals(new HashSet<>(Arrays.asList("java"))));
        System.out.println(nullable);
        System.out.println(Arrays.toString(nullable.toArray()));
        String[] target = new String[] { "old", "tail", "keep" };
        System.out.println(set.toArray(target) == target);
        System.out.println(Arrays.toString(target));
        System.out.println(Arrays.toString(set.toArray(new String[0])));
        try { set.toArray(new Integer[1]); } catch (ArrayStoreException ex) { System.out.println("array store"); }

        System.out.println(set.remove("other"));
        System.out.println(set.addAll(Collections.emptySet()));
        System.out.println(set.removeAll(Collections.emptySet()));
        System.out.println(set.retainAll(set));
        try { set.remove("java"); } catch (UnsupportedOperationException ex) { System.out.println("remove"); }
        try { set.add("java"); } catch (UnsupportedOperationException ex) { System.out.println("add"); }
        try { set.clear(); } catch (UnsupportedOperationException ex) { System.out.println("clear"); }
        try { set.removeIf(null); } catch (UnsupportedOperationException ex) { System.out.println("removeIf"); }

        Iterator<String> iterator = set.iterator();
        System.out.println(iterator.getClass().getName());
        System.out.println(iterator instanceof ListIterator);
        System.out.println(iterator.hasNext());
        iterator.forEachRemaining(value -> System.out.println(value));
        System.out.println(iterator.hasNext());
        try { iterator.next(); } catch (java.util.NoSuchElementException ex) { System.out.println("exhausted"); }
        try { iterator.remove(); } catch (UnsupportedOperationException ex) { System.out.println("iterator remove"); }

        Spliterator<String> split = nullable.spliterator();
        System.out.println(split.getClass().getName());
        System.out.println(split.trySplit() == null);
        System.out.println(split.getExactSizeIfKnown());
        System.out.println(split.characteristics());
        System.out.println(set.spliterator().characteristics());
        System.out.println(split.tryAdvance(value -> System.out.println(value == null)));
        System.out.println(split.estimateSize());
        System.out.println(split.tryAdvance(value -> System.out.println(value)));
        nullable.forEach(value -> System.out.println(value == null));

        Key key = new Key();
        Set<Key> custom = Collections.singleton(key);
        System.out.println(custom.contains(key));
        System.out.println(key.calls);
        System.out.println(custom.hashCode());
    }
}
