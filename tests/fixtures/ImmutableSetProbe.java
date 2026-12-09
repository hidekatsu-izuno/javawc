import java.util.ArrayList;
import java.util.HashSet;
import java.util.Iterator;
import java.util.Set;

public final class ImmutableSetProbe {
    public static void main(String[] args) {
        System.out.println(Set.of().size());
        Set<String> fixed = Set.of("a", "b", "c");
        System.out.println(fixed.size());
        System.out.println(fixed.contains(new String("b")));
        System.out.println(fixed.toArray().length);
        Set<String> expected = new HashSet<>();
        expected.add("c");
        expected.add("a");
        expected.add("b");
        System.out.println(fixed.equals(expected));
        System.out.println(expected.equals(fixed));
        System.out.println(expected.hashCode() == fixed.hashCode());

        String[] elements = {"x", "y", "z"};
        Set<String> varargs = Set.of(elements);
        elements[0] = "overwrite";
        System.out.println(varargs.contains("x") && !varargs.contains("overwrite"));

        ArrayList<String> source = new ArrayList<>();
        source.add("duplicate");
        source.add(new String("duplicate"));
        Set<String> copy = Set.copyOf(source);
        source.add("other");
        System.out.println(copy.size());
        System.out.println(copy.contains("duplicate"));
        try {
            Set.of("repeat", new String("repeat"));
        } catch (IllegalArgumentException expectedError) {
            System.out.println("duplicates rejected");
        }
        try {
            Set.of("present", null);
        } catch (NullPointerException expectedError) {
            System.out.println("null entries rejected");
        }
        try {
            fixed.contains(null);
        } catch (NullPointerException expectedError) {
            System.out.println("null lookups rejected");
        }
        try {
            fixed.removeAll(Set.of());
        } catch (UnsupportedOperationException expectedError) {
            System.out.println("bulk mutation rejected");
        }
        Iterator<String> iterator = fixed.iterator();
        iterator.next();
        try {
            iterator.remove();
        } catch (UnsupportedOperationException expectedError) {
            System.out.println("iterator mutation rejected");
        }
    }
}
