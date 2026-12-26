import java.util.*;

public class OpenJdkBulkProbe {
    static void check(int id, boolean ok) {
        System.out.println("JDK-" + id + (ok ? " PASS" : " FAIL"));
    }

    public static void main(String[] args) {
        check(8358143, new Random(1).ints().spliterator().getExactSizeIfKnown() == -1);
        Set<String> names = new TreeSet<>(String.CASE_INSENSITIVE_ORDER);
        names.addAll(Arrays.asList("a", "b"));
        check(6394757, !names.removeAll(Collections.singletonList("A")) && names.size() == 2);
        Set<Integer> numbers = new TreeSet<>(Arrays.asList(1, 2));
        try {
            check(6250140, !numbers.removeAll(Collections.singletonList(null)));
        } catch (NullPointerException e) { check(6250140, false); }
        Map<String, Integer> hash = new HashMap<>();
        hash.put("a", 0);
        hash.put("A", 0);
        Map<String, Integer> tree = new TreeMap<>(String.CASE_INSENSITIVE_ORDER);
        tree.put("a", 0);
        tree.put("x", 0);
        check(8244572, hash.equals(tree) == hash.entrySet().equals(tree.entrySet())
                && tree.equals(hash) == tree.entrySet().equals(hash.entrySet()));
        Map<String, Integer> identity = new IdentityHashMap<>();
        identity.put(new String("a"), 0);
        check(6588783, !identity.keySet().removeAll(Collections.singletonList(new String("a"))));
        List<Integer> list = new ArrayList<>(Arrays.asList(1, 2));
        Iterator<Integer> it = list.iterator();
        try { list.remove(-1); } catch (IndexOutOfBoundsException expected) {}
        try { check(8114832, it.next() == 1); }
        catch (ConcurrentModificationException e) { check(8114832, false); }
    }
}
