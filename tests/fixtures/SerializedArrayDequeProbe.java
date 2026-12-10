import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.Serializable;
import java.util.ArrayDeque;
import java.util.Iterator;

public class SerializedArrayDequeProbe {
    public static void main(String[] args) throws Exception {
        switch (args[0]) {
            case "emit":
                Observed deque = new Observed();
                String repeated = new String("shared");
                Marker marker = new Marker(deque);
                for (int i = 0; i < 9; i++) {
                    if (i >= 3) deque.removeFirst();
                    deque.addLast(i == 6 ? marker : i == 7 ? repeated : i == 8 ? deque : "old" + i);
                }
                deque.armed = true;
                write(new Object[] {deque, marker, repeated, deque, new ArrayDeque<Object>()});
                if (deque.sizes != 1) throw new AssertionError("writeObject did not call virtual size once");
                return;
            case "emit-mutation":
                ArrayDeque<Object> changing = new ArrayDeque<>();
                changing.addLast(new Changing(changing));
                changing.addLast("kept");
                changing.addLast("gone");
                write(changing);
                return;
            default:
                try (ObjectInputStream in = new ObjectInputStream(System.in)) {
                    check((Object[]) in.readObject());
                }
        }
    }

    private static void write(Object value) throws IOException {
        try (ObjectOutputStream out = new ObjectOutputStream(System.out)) {
            out.writeObject(value);
        }
    }

    @SuppressWarnings("unchecked")
    private static void check(Object[] values) {
        Observed deque = (Observed) values[0];
        Marker marker = (Marker) values[1];
        Iterator<Object> forward = deque.iterator();
        Iterator<Object> reverse = deque.descendingIterator();
        System.out.println("forward=" + (forward.next() == marker) + "/" + (forward.next() == values[2])
                + "/" + (forward.next() == deque) + "/" + forward.hasNext());
        System.out.println("reverse=" + (reverse.next() == deque) + "/" + (reverse.next() == values[2])
                + "/" + (reverse.next() == marker) + "/" + reverse.hasNext());
        System.out.println("identity=" + (deque == values[3]) + "/" + (marker.owner == deque)
                + "/" + (deque.self == deque));
        System.out.println("read=" + marker.sizeDuringRead + "/" + marker.emptyHeadDuringRead
                + "/" + deque.sizeDuringRead);
        System.out.println("poll=" + (deque.removeFirst() == marker) + "/" + (deque.removeLast() == deque)
                + "/" + (deque.removeFirst() == values[2]) + "/" + deque.isEmpty());

        ArrayDeque<Object> empty = (ArrayDeque<Object>) values[4];
        empty.addFirst("first");
        empty.addLast("last");
        System.out.println("empty=" + empty.pollFirst() + "/" + empty.pollLast() + "/" + empty.poll());
        ObjectStreamClass descriptor = ObjectStreamClass.lookup(ArrayDeque.class);
        System.out.println(descriptor.getSerialVersionUID() + "/" + descriptor.getFields().length);
    }

    private static final class Observed extends ArrayDeque<Object> {
        private static final long serialVersionUID = 43L;
        private final Observed self = this;
        private transient boolean armed;
        private transient int sizes;
        private transient int sizeDuringRead;

        Observed() {
            super(3);
        }

        @Override
        public int size() {
            if (armed) sizes++;
            return super.size();
        }

        @Override
        public Iterator<Object> iterator() {
            if (armed) throw new AssertionError("writeObject used the public iterator");
            return super.iterator();
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            sizeDuringRead = size();
        }
    }

    private static final class Marker implements Serializable {
        private static final long serialVersionUID = 47L;
        private final Observed owner;
        private transient int sizeDuringRead;
        private transient boolean emptyHeadDuringRead;

        Marker(Observed owner) {
            this.owner = owner;
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            sizeDuringRead = owner.size();
            emptyHeadDuringRead = owner.peekFirst() == null;
        }
    }

    private static final class Changing implements Serializable {
        private static final long serialVersionUID = 53L;
        private final ArrayDeque<Object> owner;

        Changing(ArrayDeque<Object> owner) {
            this.owner = owner;
        }

        private void writeObject(ObjectOutputStream out) throws IOException {
            out.defaultWriteObject();
            owner.pollLast();
        }
    }
}
