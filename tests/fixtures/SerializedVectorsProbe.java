import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.ObjectStreamField;
import java.io.Serializable;
import java.io.StreamCorruptedException;
import java.util.Stack;
import java.util.Vector;

public final class SerializedVectorsProbe {
    private static final class Derived extends Vector<Object> {
        private static final long serialVersionUID = 1L;

        Derived() {
            super(3, 5);
        }

        int increment() {
            return capacityIncrement;
        }

        @Override
        public Object[] toArray() {
            throw new AssertionError("The default wire fields do not use a virtual snapshot");
        }
    }

    private static final class Marker implements Serializable {
        private static final long serialVersionUID = 2L;
        Derived owner;

        private void writeObject(ObjectOutputStream output) throws IOException {
            if (Thread.holdsLock(owner)) {
                throw new AssertionError("Vector monitor held during element callback");
            }
            owner.set(1, "changed");
            owner.remove(2);
            output.defaultWriteObject();
        }
    }

    private static final class Typed extends Vector<String> {
        private static final long serialVersionUID = 3L;
        String[] alias;

        Typed() {
            super(0, 7);
            alias = new String[] { "first", "second", null };
            elementData = alias;
            elementCount = 2;
        }

        boolean keepsArrayType() {
            return elementData instanceof String[];
        }

        boolean keepsSeparateArray() {
            return elementData != alias;
        }
    }

    private static Object[] graph() {
        Derived vector = new Derived();
        Marker marker = new Marker();
        marker.owner = vector;
        String shared = new String("shared");
        Stack<Object> stack = new Stack<Object>();
        vector.add(marker);
        vector.add(shared);
        vector.add(null);
        vector.add(stack);
        stack.push(shared);
        stack.push(vector);
        return new Object[] { vector, stack, shared, new Vector<String>(0), new Typed() };
    }

    private static void inspect(Object[] graph) {
        Derived vector = (Derived) graph[0];
        Stack<?> stack = (Stack<?>) graph[1];
        String shared = (String) graph[2];
        Vector<?> empty = (Vector<?>) graph[3];
        Typed typed = (Typed) graph[4];
        Marker marker = (Marker) vector.get(0);
        System.out.println("vector " + vector.size() + " " + vector.capacity() + " " + vector.increment());
        System.out.println("graph " + (marker.owner == vector) + " " + (vector.get(1) == shared)
                + " " + (vector.get(2) == null) + " " + (vector.get(3) == stack));
        System.out.println("stack " + stack.capacity() + " " + (stack.peek() == vector) + " "
                + stack.search(shared) + " " + (stack.pop() == vector) + " " + (stack.pop() == shared));
        vector.ensureCapacity(9);
        empty.ensureCapacity(1);
        System.out.println("growth " + vector.capacity() + " " + empty.capacity());
        typed.alias[0] = "mutated";
        System.out.println("typed " + typed.size() + " " + typed.capacity() + " "
                + typed.keepsArrayType() + " " + typed.keepsSeparateArray() + " " + typed.get(0));
        for (Class<?> type : new Class<?>[] { Vector.class, Stack.class }) {
            ObjectStreamClass descriptor = ObjectStreamClass.lookup(type);
            System.out.println(type.getName() + " " + descriptor.getSerialVersionUID());
            for (ObjectStreamField field : descriptor.getFields()) {
                System.out.println(field.getName() + " " + field.getTypeCode() + " " + field.getTypeString());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        String mode = args[0];
        if (mode.equals("emit")) {
            Object[] objects = graph();
            ObjectOutputStream output = new ObjectOutputStream(System.out);
            output.writeObject(objects);
            Derived vector = (Derived) objects[0];
            if (vector.size() != 3 || !vector.get(1).equals("changed")) {
                throw new AssertionError("Element callback did not mutate the original vector");
            }
            output.flush();
        } else if (mode.equals("emit-small")) {
            Vector<String> vector = new Vector<String>(3, 5);
            vector.add("small");
            ObjectOutputStream output = new ObjectOutputStream(System.out);
            output.writeObject(vector);
            output.flush();
        } else {
            ObjectInputStream input = new ObjectInputStream(System.in);
            if (mode.equals("read-invalid")) {
                try {
                    input.readObject();
                    throw new AssertionError("Accepted inconsistent vector internals");
                } catch (StreamCorruptedException expected) {
                    System.out.println(expected.getClass().getName() + " " + expected.getMessage());
                }
            } else if (mode.equals("repack")) {
                ObjectOutputStream output = new ObjectOutputStream(System.out);
                output.writeObject(input.readObject());
                output.flush();
            } else {
                inspect((Object[]) input.readObject());
            }
        }
    }
}
