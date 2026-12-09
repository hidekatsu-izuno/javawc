import java.util.AbstractCollection;
import java.util.Arrays;
import java.util.Collections;
import java.util.Enumeration;
import java.util.Iterator;
import java.util.ListIterator;
import java.util.RandomAccess;
import java.util.Stack;
import java.util.Vector;

public final class VectorStackProbe {
    static final class VisibleVector extends Vector<Object> {
        VisibleVector(int capacity, int increment) { super(capacity, increment); }

        void substitute(String[] storage, int count, int increment) {
            elementData = storage;
            elementCount = count;
            capacityIncrement = increment;
        }

        String storageType() { return elementData.getClass().getName(); }

        int modificationCount() { return modCount; }
    }

    static final class StackOverride extends Stack<String> {
        @Override public String peek() {
            System.out.println("peek override held=" + Thread.holdsLock(this));
            return super.peek();
        }
    }

    static final class Source extends AbstractCollection<String> {
        private final Vector<String> target;
        Source(Vector<String> target) { this.target = target; }
        public Iterator<String> iterator() { return Collections.emptyIterator(); }
        public int size() { return 1; }
        @Override public Object[] toArray() {
            System.out.println("source holds target=" + Thread.holdsLock(target));
            return new Object[] { "bulk" };
        }
    }

    static void expect(Runnable action) {
        try {
            action.run();
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName() + " " + ex.getMessage());
        }
    }

    public static void main(String[] args) {
        System.out.println(new Vector<>().capacity() + " " + new Stack<>().capacity());
        Vector<String> vector = new Vector<>(2, 3);
        vector.add("A");
        vector.addElement(null);
        vector.insertElementAt("B", 1);
        System.out.println(vector.capacity() + " " + vector.size() + " " + (vector instanceof RandomAccess));
        System.out.println(vector.firstElement() + " " + vector.lastElement() + " "
            + vector.indexOf("B", 1) + " " + vector.lastIndexOf(null, 2));
        System.out.println(vector.set(0, "a"));
        vector.setElementAt("C", 2);
        System.out.println(vector.get(0) + " " + vector.elementAt(2));
        expect(() -> vector.get(3));
        expect(() -> vector.elementAt(3));
        expect(() -> vector.get(-1));
        expect(() -> vector.lastIndexOf("C", 3));
        expect(() -> vector.listIterator(4));

        vector.setSize(6);
        System.out.println(vector.capacity() + " " + vector.size() + " " + vector.get(5));
        vector.setSize(3);
        vector.trimToSize();
        System.out.println(vector.capacity() + " " + vector.size());
        vector.ensureCapacity(8);
        System.out.println(vector.capacity());
        String[] copy = vector.toArray(new String[0]);
        System.out.println(copy.getClass().getName() + " " + copy.length + " " + copy[1]);
        String[] destination = { "a", "b", "c", "stop", "remain" };
        System.out.println((vector.toArray(destination) == destination) + " " + destination[3] + " " + destination[4]);
        vector.copyInto(destination);
        System.out.println(destination[2]);

        Iterator<String> invalidated = vector.iterator();
        vector.ensureCapacity(1);
        expect(() -> invalidated.next());
        ListIterator<String> cursor = vector.listIterator(1);
        System.out.println(cursor.previous());
        cursor.set("zero");
        cursor.add("new");
        System.out.println(cursor.next() + " " + cursor.nextIndex());
        cursor.remove();
        System.out.println(vector.get(0) + " " + vector.size());
        vector.iterator().forEachRemaining(e -> System.out.println(e + " " + Thread.holdsLock(vector)));

        Enumeration<String> elements = vector.elements();
        System.out.println(elements.nextElement());
        vector.addElement("grown");
        while (elements.hasMoreElements()) {
            System.out.println(elements.nextElement());
        }
        expect(() -> elements.nextElement());
        vector.addAll(new Source(vector));
        vector.addAll(0, Arrays.asList("head1", "head2"));
        System.out.println(vector.get(0) + " " + vector.lastElement() + " " + vector.size());

        VisibleVector field = new VisibleVector(0, 0);
        field.substitute(new String[] { "protected" }, 1, 2);
        field.add("extra");
        System.out.println(field.storageType() + " " + field.capacity() + " " + field.get(0));
        expect(() -> field.add(42));
        field.trimToSize();
        System.out.println(field.storageType() + " " + field.size() + " " + field.capacity());
        System.out.println(field.modificationCount());
        VisibleVector clone = (VisibleVector) field.clone();
        clone.add("cloned");
        System.out.println(clone.storageType() + " " + clone.modificationCount() + " " + clone.size() + " " + field.size());

        StackOverride stack = new StackOverride();
        System.out.println(stack.empty());
        expect(() -> stack.pop());
        System.out.println(stack.push("x"));
        stack.push(null);
        stack.push("x");
        System.out.println(stack.search("x") + " " + stack.search(null) + " " + stack.search("missing"));
        System.out.println(stack.pop());
        System.out.println(stack.pop());
        System.out.println(stack.peek());
        System.out.println(Thread.holdsLock(stack));
    }
}
