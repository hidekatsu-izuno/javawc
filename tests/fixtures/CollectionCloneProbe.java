import java.util.*;

public class CollectionCloneProbe {
    static final class TaggedList extends ArrayList<Object> {
        final Object marker = new Object();
        int version() { return modCount; }
        @Override public Object[] toArray() { throw new AssertionError(); }
    }

    static final class TaggedSet extends LinkedHashSet<Object> {
        final Object marker = new Object();
        boolean cloning;
        @Override public Iterator<Object> iterator() {
            if (cloning) throw new AssertionError();
            return super.iterator();
        }
    }

    @SuppressWarnings("unchecked")
    public static void main(String[] args) {
        Object shared = new Object();
        HashSet<Object> set = new HashSet<>();
        set.add(null);
        set.add(shared);
        Iterator<Object> it = set.iterator();
        HashSet<Object> copy = (HashSet<Object>) set.clone();
        System.out.println(copy != set && copy.contains(shared) && copy.contains(null));
        copy.clear();
        Object first = it.next();
        System.out.println(first == shared || first == null);
        System.out.println(set.size() + "/" + copy.size());
        set.remove(shared);
        copy.add("added");
        System.out.println(set.contains("added"));

        TaggedSet ordered = new TaggedSet();
        ordered.add("a");
        ordered.add(null);
        ordered.add("b");
        ordered.cloning = true;
        TaggedSet other = (TaggedSet) ordered.clone();
        ordered.cloning = other.cloning = false;
        System.out.println(other.marker == ordered.marker);
        other.remove("a");
        other.add("a");
        ordered.remove(null);
        System.out.println(Arrays.toString(ordered.toArray()));
        System.out.println(Arrays.toString(other.toArray()));

        TaggedList list = new TaggedList();
        list.add(shared);
        list.add(null);
        Iterator<Object> before = list.iterator();
        TaggedList duplicate = (TaggedList) list.clone();
        System.out.println(duplicate.marker == list.marker);
        System.out.println(duplicate.version());
        System.out.println(duplicate.get(0) == shared);
        duplicate.set(0, "changed");
        duplicate.add("more");
        System.out.println(before.next() == shared);
        list.clear();
        System.out.println(duplicate);
        ArrayList<String> empty = new ArrayList<>();
        ArrayList<String> fresh = (ArrayList<String>) empty.clone();
        fresh.add("first");
        System.out.println(empty + "/" + fresh);
        System.out.println(((HashSet<?>) new HashSet<>().clone()).isEmpty());
    }
}
