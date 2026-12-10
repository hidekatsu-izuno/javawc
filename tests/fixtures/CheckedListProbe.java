import java.io.Serializable;
import java.util.AbstractCollection;
import java.util.AbstractList;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;
import java.util.LinkedList;
import java.util.List;
import java.util.ListIterator;
import java.util.RandomAccess;

@SuppressWarnings({"rawtypes", "unchecked"})
public final class CheckedListProbe {
    public static void main(String[] args) {
        List backing = new ArrayList(Arrays.asList("one", "two", "three"));
        List checked = Collections.checkedList(backing, CharSequence.class);
        System.out.println(view(checked) + " " + (checked instanceof Serializable)
                + " " + checked.getClass().getSuperclass().getName());
        checked.add(new StringBuilder("four"));
        checked.add(null);
        backing.set(1, "other");
        System.out.println("live " + checked + " " + checked.equals(backing) + " "
                + backing.equals(checked) + " " + (checked.hashCode() == backing.hashCode()));
        System.out.println("lookup " + checked.indexOf(4) + " " + checked.lastIndexOf(null)
                + " " + checked.contains(3) + " " + checked.get(0));
        outcome("element", () -> checked.add(5));
        outcome("set", () -> checked.set(0, 2));
        outcome("type before index", () -> checked.add(-1, 2));
        outcome("index", () -> checked.add(-1, "zero"));
        outcome("null list", () -> Collections.checkedList(null, String.class));
        outcome("null type", () -> Collections.checkedList(backing, null));

        outcome("append prevalidation", () -> checked.addAll(Arrays.asList("valid", 9, "last")));
        outcome("indexed prevalidation", () -> checked.addAll(1, Arrays.asList("valid", 9)));
        System.out.println("no partial insert " + checked);
        checked.addAll(1, Arrays.asList("a", "b"));
        checked.addAll(Arrays.asList("tail", null));
        System.out.println("bulk " + checked);
        customBatch();

        ListIterator it = checked.listIterator(1);
        outcome("iterator type before state", () -> it.set(0));
        outcome("iterator state", () -> it.set("x"));
        System.out.println("cursor " + it.nextIndex() + " " + it.previousIndex() + " " + it.next());
        outcome("iterator set", () -> it.set(6));
        outcome("iterator add", () -> it.add(6));
        it.set("A");
        it.add("B");
        System.out.println("previous " + it.hasPrevious() + " " + it.previous());
        it.remove();
        System.out.println("iterated " + checked);

        List sub = checked.subList(1, 4);
        List nested = sub.subList(1, 2);
        System.out.println("subviews " + view(sub) + " " + view(nested) + " " + sub + " " + nested);
        outcome("nested set", () -> nested.set(0, 5));
        outcome("sublist iterator", () -> sub.listIterator().add(5));
        outcome("sublist batch", () -> sub.addAll(Arrays.asList("good", 4)));
        nested.set(0, "changed");
        sub.add("end");
        System.out.println("sublist live " + checked + " " + sub);
        ListIterator stale = sub.listIterator();
        sub.add("new");
        outcome("iterator invalidation", stale::next);

        List sequence = Collections.checkedList(new LinkedList(Arrays.asList("zero", "one", "two")), String.class);
        List sequenceSub = sequence.subList(1, 3);
        sequenceSub.listIterator(1).add("middle");
        System.out.println("sequential " + view(sequence) + " " + view(sequenceSub) + " " + sequence);
        outcome("sequential element", () -> sequenceSub.add(24));

        List exposing = new IteratingList(new ArrayList(Arrays.asList("wrapped", "iterator")));
        List view = Collections.checkedList(exposing, String.class);
        Iterator cursor = view.iterator();
        System.out.println("iterator shape " + (exposing.iterator() instanceof ListIterator)
                + " " + (cursor instanceof ListIterator) + " " + (view.listIterator() instanceof ListIterator));
        System.out.println("ordinary iterator " + cursor.next());
        cursor.remove();
        List copied = new ArrayList();
        cursor.forEachRemaining(copied::add);
        System.out.println("remaining " + copied + " " + view);

        List callbacks = Collections.checkedList(new ArrayList(Arrays.asList("b", "a", "c")), String.class);
        outcome("replaceAll type", () -> callbacks.replaceAll(o -> "a".equals(o) ? 1 : ((String) o).toUpperCase()));
        System.out.println("replaceAll partial " + callbacks);
        outcome("null operator", () -> callbacks.replaceAll(null));
        callbacks.replaceAll(o -> ((String) o).toLowerCase());
        callbacks.sort(null);
        List traversal = new ArrayList();
        callbacks.forEach(traversal::add);
        System.out.println("read " + traversal + " " + Arrays.toString(callbacks.toArray(new String[0])));
        System.out.println("predicate " + callbacks.removeIf("b"::equals) + " " + callbacks);
        List immutable = Collections.checkedList(Collections.unmodifiableList(Arrays.asList("a")), String.class);
        outcome("typed immutable", () -> immutable.add("b"));
        outcome("wrong immutable", () -> immutable.add(4));
    }

    private static String view(List list) {
        return list.getClass().getName() + ":" + (list instanceof RandomAccess);
    }

    private static void customBatch() {
        List checked = Collections.checkedList(new ArrayList(), String.class);
        Batch source = new Batch("valid");
        checked.addAll(source);
        source.values.set(0, 4);
        outcome("custom batch type", () -> checked.addAll(1, source));
        source.values.set(0, "converted");
        source.useRawArray = true;
        checked.addAll(source);
        source.values.set(0, 5);
        outcome("custom array type", () -> checked.addAll(source));
        System.out.println("batch dispatch " + source.typedCalls + " " + source.plainCalls
                + " " + source.prototype.getClass().getName() + " " + source.reused + " " + checked);
    }

    private static void outcome(String label, Runnable operation) {
        try {
            operation.run();
            System.out.println(label + " succeeded");
        } catch (RuntimeException failure) {
            System.out.println(label + " " + failure.getClass().getSimpleName()
                    + (failure instanceof ClassCastException || failure instanceof NullPointerException
                    ? " " + failure.getMessage() : ""));
        }
    }

    private static final class Batch extends AbstractCollection<Object> {
        private final List<Object> values;
        private int typedCalls;
        private int plainCalls;
        private Object[] prototype;
        private boolean reused = true;
        private boolean useRawArray;

        Batch(Object value) { values = Arrays.asList(value); }
        public Iterator<Object> iterator() { return values.iterator(); }
        public int size() { return values.size(); }
        public Object[] toArray() {
            plainCalls++;
            return values.toArray();
        }
        public <T> T[] toArray(T[] target) {
            typedCalls++;
            if (prototype == null) {
                prototype = target;
            } else {
                reused &= prototype == target;
            }
            return useRawArray ? (T[]) values.toArray() : values.toArray(target);
        }
    }

    private static final class IteratingList extends AbstractList<Object> {
        private final List<Object> base;

        IteratingList(List<Object> base) {
            this.base = base;
        }

        public Object get(int index) { return base.get(index); }
        public int size() { return base.size(); }
        public Iterator<Object> iterator() { return base.listIterator(); }
        public ListIterator<Object> listIterator(int index) { return base.listIterator(index); }
    }
}
