import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InvalidObjectException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.Serializable;
import java.util.ConcurrentModificationException;
import java.util.HashSet;
import java.util.Iterator;
import java.util.LinkedHashSet;
import java.util.TreeSet;

public class SerializedHashSetsProbe {
    public static void main(String[] args) throws Exception {
        switch (args[0]) {
            case "emit":
                String shared = new String("b");
                HashSet<Object> ordinary = new HashSet<>(32, 0.5f);
                ordinary.add(shared);
                ordinary.add(null);
                ordinary.add("a");
                Observed ordered = new Observed();
                Marker marker = new Marker(ordered);
                ordered.add("first");
                ordered.add(marker);
                ordered.add(shared);
                ordered.add(null);
                ordered.armed = true;
                write(new Object[] {ordinary, ordered, marker, shared, ordered,
                                    new HashSet<Object>(), new LinkedHashSet<Object>()});
                return;
            case "emit-collisions":
                HashSet<String> collisions = new HashSet<>();
                collisions.add("Aa");
                collisions.add("BB");
                collisions.add("Ea");
                write(collisions);
                return;
            case "read-collisions":
                @SuppressWarnings("unchecked")
                HashSet<String> collisionResult = (HashSet<String>) read();
                System.out.println(new TreeSet<>(collisionResult));
                return;
            case "emit-small":
                HashSet<String> small = new HashSet<>();
                small.add("one");
                write(small);
                return;
            case "read-invalid":
                try {
                    read();
                    throw new AssertionError("invalid hash set stream was accepted");
                } catch (InvalidObjectException expected) {
                    System.out.println(expected.getMessage());
                }
                return;
            case "mutate":
                LinkedHashSet<Object> changed = new LinkedHashSet<>();
                changed.add(new Changing(changed));
                changed.add("gone");
                try (ObjectOutputStream out = new ObjectOutputStream(new ByteArrayOutputStream())) {
                    out.writeObject(changed);
                    throw new AssertionError("modified backing iterator did not fail");
                } catch (ConcurrentModificationException expected) {
                    System.out.println(expected.getClass().getName());
                }
                return;
            case "repack":
                write(read());
                return;
            default:
                check((Object[]) read());
        }
    }

    private static void write(Object value) throws IOException {
        try (ObjectOutputStream out = new ObjectOutputStream(System.out)) {
            out.writeObject(value);
        }
    }

    private static Object read() throws IOException, ClassNotFoundException {
        try (ObjectInputStream in = new ObjectInputStream(System.in)) {
            return in.readObject();
        }
    }

    @SuppressWarnings("unchecked")
    private static void check(Object[] values) {
        HashSet<Object> ordinary = (HashSet<Object>) values[0];
        Observed ordered = (Observed) values[1];
        Marker marker = (Marker) values[2];
        Iterator<Object> members = ordered.iterator();
        System.out.println("ordinary=" + ordinary.size() + "/" + ordinary.contains("a")
                + "/" + ordinary.contains(values[3]) + "/" + ordinary.contains(null));
        System.out.println("ordered=" + members.next() + "/" + (members.next() == marker)
                + "/" + (members.next() == values[3]) + "/" + (members.next() == null)
                + "/" + members.hasNext());
        System.out.println("identity=" + (ordered == values[4]) + "/" + (ordered.self == ordered)
                + "/" + (marker.owner == ordered));
        System.out.println("read=" + marker.sizeDuringRead + "/" + marker.sawFirst
                + "/" + ordered.sizeDuringRead + "/" + ordered.addsDuringRead);
        ordered.remove(null);
        ordered.add("new");
        System.out.println("updated=" + ordered + "/" + ((HashSet<?>) values[5]).isEmpty()
                + "/" + ((LinkedHashSet<?>) values[6]).isEmpty());
        for (Class<?> type : new Class<?>[] {HashSet.class, LinkedHashSet.class}) {
            ObjectStreamClass descriptor = ObjectStreamClass.lookup(type);
            System.out.println(descriptor.getSerialVersionUID() + "/" + descriptor.getFields().length);
        }
    }

    private static final class Observed extends LinkedHashSet<Object> {
        private static final long serialVersionUID = 13L;
        private final Observed self = this;
        private transient boolean armed;
        private transient int adds;
        private transient int sizeDuringRead;
        private transient int addsDuringRead;

        Observed() {
            super(32, Float.POSITIVE_INFINITY);
        }

        @Override
        public boolean add(Object value) {
            adds++;
            return super.add(value);
        }

        @Override
        public Iterator<Object> iterator() {
            if (armed) throw new AssertionError("HashSet used the public iterator");
            return super.iterator();
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            addsDuringRead = adds;
            sizeDuringRead = size();
        }
    }

    private static final class Marker implements Serializable {
        private static final long serialVersionUID = 19L;
        private final Observed owner;
        private transient int sizeDuringRead;
        private transient boolean sawFirst;

        Marker(Observed owner) {
            this.owner = owner;
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            sizeDuringRead = owner.size();
            sawFirst = owner.contains("first");
        }

        @Override
        public int hashCode() {
            return 43;
        }

        @Override
        public String toString() {
            return "marker";
        }
    }

    private static final class Changing implements Serializable {
        private static final long serialVersionUID = 23L;
        private final LinkedHashSet<Object> owner;

        Changing(LinkedHashSet<Object> owner) {
            this.owner = owner;
        }

        private void writeObject(ObjectOutputStream out) throws IOException {
            out.defaultWriteObject();
            owner.remove("gone");
        }
    }
}
