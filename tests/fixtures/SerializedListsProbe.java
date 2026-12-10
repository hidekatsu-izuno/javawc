import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.ObjectStreamField;
import java.io.OutputStream;
import java.io.Serializable;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.ConcurrentModificationException;
import java.util.Iterator;
import java.util.LinkedList;
import java.util.List;

@SuppressWarnings({"rawtypes", "unchecked"})
public final class SerializedListsProbe {
    public static void main(String[] args) throws Exception {
        String mode = args.length == 0 ? "self" : args[0];
        if (mode.equals("emit")) {
            write(System.out);
        } else if (mode.equals("read")) {
            read(System.in);
        } else if (mode.equals("mutate")) {
            mutation();
        } else {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            write(bytes);
            read(new ByteArrayInputStream(bytes.toByteArray()));
        }
    }

    private static void write(OutputStream stream) throws IOException {
        ObjectOutputStream out = new ObjectOutputStream(stream);
        String token = new String("shared-Ω");
        String[] array = {token, null, token};
        List<String> fixed = Arrays.asList(array);
        List<String> singleton = Collections.singletonList(token);
        List<Object> empty = Collections.emptyList();
        ArrayList<Object> ordinary = new ArrayList<>(19);
        PayloadLinkedList linked = new PayloadLinkedList();
        ordinary.add(new Observer(ordinary));
        ordinary.add(fixed);
        ordinary.add(linked);
        ordinary.add(ordinary);
        linked.append(token);
        linked.append(null);
        linked.append(ordinary);
        linked.append(linked);
        out.writeObject(new Object[] {ordinary, fixed, array, singleton, empty, linked});
        out.writeObject(fixed);
        out.writeObject(empty);
        out.writeUnshared(empty);
        out.flush();
    }

    private static void read(InputStream stream) throws Exception {
        ObjectInputStream in = new ObjectInputStream(stream);
        Object[] graph = (Object[]) in.readObject();
        ArrayList<Object> ordinary = (ArrayList<Object>) graph[0];
        List<String> fixed = (List<String>) graph[1];
        String[] array = (String[]) graph[2];
        List<String> singleton = (List<String>) graph[3];
        PayloadLinkedList linked = (PayloadLinkedList) graph[5];
        Observer observer = (Observer) ordinary.get(0);
        System.out.println("arraylist " + ordinary.size() + " " + observer.sizeDuringRead
                + " " + (observer.owner == ordinary) + " " + (ordinary.get(3) == ordinary)
                + " " + (ordinary.get(2) == linked));
        System.out.println("linked " + linked.tag + " " + linked.size() + " " + (linked.get(1) == null)
                + " " + (linked.get(2) == ordinary) + " " + (linked.getLast() == linked));
        System.out.println("shared " + (ordinary.get(1) == fixed) + " " + (array[0] == fixed.get(2))
                + " " + (linked.getFirst() == singleton.get(0)) + " " + (in.readObject() == fixed));
        fixed.set(1, "updated");
        array[2] = "backing";
        System.out.println("fixed " + array[1] + " " + fixed.get(2));
        try { ((List) fixed).set(0, new Object()); }
        catch (ArrayStoreException expected) { System.out.println("array type preserved"); }
        try { singleton.set(0, "invalid"); }
        catch (UnsupportedOperationException expected) { System.out.println("singleton immutable"); }
        System.out.println("empty " + (graph[4] == Collections.emptyList()) + " " + (in.readObject() == graph[4])
                + " " + (in.readUnshared() == graph[4]));
        wire(fixed);
        wire(singleton);
        wire(linked);
    }

    private static void wire(Object value) {
        ObjectStreamClass type = ObjectStreamClass.lookup(value.getClass());
        StringBuilder text = new StringBuilder(type.getName());
        text.append(' ').append(type.getSerialVersionUID());
        for (ObjectStreamField field : type.getFields()) {
            text.append(' ').append(field.getName()).append('=').append(field.getTypeString());
        }
        System.out.println(text.toString());
    }

    private static void mutation() throws IOException {
        ArrayList<Object> list = new ArrayList<>();
        list.add(new Mutator(list));
        try {
            new ObjectOutputStream(new ByteArrayOutputStream()).writeObject(list);
            System.out.println("no mutation error");
        } catch (ConcurrentModificationException expected) {
            System.out.println("caught concurrent modification " + list.size());
        }
    }

    static final class Observer implements Serializable {
        private static final long serialVersionUID = 53L;
        private final ArrayList<?> owner;
        private transient int sizeDuringRead;

        Observer(ArrayList<?> owner) { this.owner = owner; }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            sizeDuringRead = owner.size();
        }
    }

    static final class Mutator implements Serializable {
        private static final long serialVersionUID = 67L;
        private final ArrayList<Object> owner;

        Mutator(ArrayList<Object> owner) { this.owner = owner; }

        private void writeObject(ObjectOutputStream out) throws IOException {
            out.defaultWriteObject();
            owner.add("during write");
        }
    }

    static final class PayloadLinkedList extends LinkedList<Object> {
        private static final long serialVersionUID = 83L;
        private final String tag = new String("linked subclass");

        void append(Object item) { super.add(item); }
        @Override public boolean add(Object item) { throw new AssertionError("virtual add"); }
        @Override public Iterator<Object> iterator() { throw new AssertionError("virtual iterator"); }
    }
}
