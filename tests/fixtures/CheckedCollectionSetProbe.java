import java.io.Serializable;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.Iterator;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import java.util.SortedSet;
import java.util.TreeSet;

@SuppressWarnings({"rawtypes", "unchecked"})
public final class CheckedCollectionSetProbe {
    public static void main(String[] args) throws NoSuchMethodException {
        collection();
        set();
        System.out.println(Collections.class.getMethod("checkedCollection", Collection.class, Class.class)
                .toGenericString());
        System.out.println(Collections.class.getMethod("checkedSet", Set.class, Class.class).toGenericString());
    }

    private static void collection() {
        List backing = new ArrayList(Arrays.asList("start", "tail"));
        Collection<String> checked = Collections.checkedCollection(backing, String.class);
        Collection raw = checked;
        Collection<String> sibling = Collections.checkedCollection(backing, String.class);
        System.out.println("collection " + checked.getClass().getName() + " " + (checked instanceof List)
                + " " + (checked instanceof Serializable) + " " + checked.equals(checked)
                + " " + checked.equals(backing) + " " + checked.equals(sibling));
        outcome("collection source", () -> Collections.checkedCollection(null, String.class));
        outcome("collection type", () -> Collections.checkedCollection(backing, null));
        outcome("collection add", () -> raw.add(1));
        outcome("collection batch", () -> raw.addAll(Arrays.asList("valid", 2)));
        System.out.println("collection invalid batch " + backing);
        checked.addAll(Arrays.asList("three", null));
        backing.add(3);
        Iterator iterator = raw.iterator();
        System.out.println("collection first " + iterator.next());
        iterator.remove();
        List remaining = new ArrayList();
        iterator.forEachRemaining(remaining::add);
        System.out.println("collection live " + remaining + " " + checked.remove(3) + " " + backing);
        checked.removeIf("tail"::equals);
        System.out.println("collection array " + Arrays.toString(checked.toArray(new String[0])));
        checked.clear();
        System.out.println("collection cleared " + backing.isEmpty());
    }

    private static void set() {
        Set backing = new LinkedHashSet(Arrays.asList("one", "two"));
        Set<String> checked = Collections.checkedSet(backing, String.class);
        Set raw = checked;
        Set<String> sibling = Collections.checkedSet(backing, String.class);
        System.out.println("set " + checked.getClass().getName() + " " + checked.getClass().getSuperclass().getName()
                + " " + (checked instanceof Serializable) + " " + checked.equals(checked)
                + " " + checked.equals(backing) + " " + backing.equals(checked) + " " + checked.equals(sibling)
                + " " + (backing.hashCode() == checked.hashCode()));
        outcome("set source", () -> Collections.checkedSet(null, String.class));
        outcome("set type", () -> Collections.checkedSet(backing, null));
        outcome("set add", () -> raw.add(3));
        outcome("set batch", () -> raw.addAll(Arrays.asList("valid", 4)));
        System.out.println("set invalid batch " + backing);
        System.out.println("set duplicate " + checked.add("two"));
        checked.addAll(Arrays.asList("three", null));
        backing.add("four");
        Iterator<String> iterator = checked.iterator();
        System.out.println("set first " + iterator.next());
        iterator.remove();
        System.out.println("set live " + checked + " " + backing);
        Set sortedBacking = new TreeSet(Arrays.asList("a", "b"));
        Set sortedChecked = Collections.checkedSet(sortedBacking, String.class);
        System.out.println("set wrapping sorted backing " + (sortedChecked instanceof SortedSet) + " " + sortedChecked);
        outcome("set null at sorted backing", () -> sortedChecked.add(null));
    }

    private static void outcome(String label, Runnable operation) {
        try {
            operation.run();
            System.out.println(label + " succeeded");
        } catch (RuntimeException failure) {
            String message = failure.getMessage();
            System.out.println(label + " " + failure.getClass().getSimpleName()
                    + (message == null ? "" : " " + message));
        }
    }
}
