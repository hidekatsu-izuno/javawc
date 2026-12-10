import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.Serializable;
import java.util.Arrays;
import java.util.Comparator;
import java.util.PriorityQueue;

public class SerializedPriorityQueueProbe {
    public static void main(String[] args) throws Exception {
        switch (args[0]) {
            case "emit":
                emit();
                return;
            case "emit-small":
                PriorityQueue<String> small = new PriorityQueue<>();
                small.add("one");
                try (ObjectOutputStream out = new ObjectOutputStream(System.out)) {
                    out.writeObject(small);
                }
                return;
            case "emit-mutation":
                PriorityQueue<Changing> changing = new PriorityQueue<>();
                changing.add(new Changing(0, changing));
                changing.add(new Changing(1, changing));
                changing.add(new Changing(2, changing));
                try (ObjectOutputStream out = new ObjectOutputStream(System.out)) {
                    out.writeObject(changing);
                }
                return;
            case "read-invalid":
                try (ObjectInputStream in = new ObjectInputStream(System.in)) {
                    in.readObject();
                    throw new AssertionError("negative size was accepted");
                } catch (java.io.StreamCorruptedException | NegativeArraySizeException expected) {
                    System.out.println(expected.getClass().getName() + "/" + expected.getMessage());
                }
                return;
            default:
                try (ObjectInputStream in = new ObjectInputStream(System.in)) {
                    check((Object[]) in.readObject());
                }
        }
    }

    private static void emit() throws IOException {
        PriorityQueue<String> natural = new PriorityQueue<>(47);
        String sharedText = new String("m");
        natural.add("z");
        natural.add(sharedText);
        natural.add("a");
        natural.add(sharedText);
        Order order = new Order();
        Guarded custom = new Guarded(order);
        order.owner = custom;
        Item high = new Item(7, custom);
        Item low = new Item(2, custom);
        custom.add(low);
        custom.add(high);
        custom.add(new Item(4, custom));
        custom.add(high);
        custom.armed = true;
        try (ObjectOutputStream out = new ObjectOutputStream(System.out)) {
            out.writeObject(new Object[] {natural, custom, order, high, sharedText,
                                          new PriorityQueue<String>(), custom, low});
        }
    }

    @SuppressWarnings("unchecked")
    private static void check(Object[] graph) {
        PriorityQueue<String> natural = (PriorityQueue<String>) graph[0];
        Guarded custom = (Guarded) graph[1];
        Order ordering = (Order) graph[2];
        Item high = (Item) graph[3];
        Item low = (Item) graph[7];
        PriorityQueue<String> empty = (PriorityQueue<String>) graph[5];
        System.out.println("heap=" + Arrays.toString(natural.toArray()) + "/"
                + Arrays.toString(custom.toArray()));
        System.out.println("identity=" + (ordering == custom.comparator()) + "/"
                + (ordering.owner == custom) + "/" + (high.owner == custom) + "/"
                + (custom == graph[6]) + "/" + (natural.comparator() == null));
        System.out.println("reads=" + ordering.sizeDuringRead + "/" + ordering.comparisons
                + "/" + high.sizeDuringRead + "/" + high.headDuringRead
                + "/" + low.sizeDuringRead + "/" + low.headDuringRead);
        System.out.println("natural=" + natural.poll() + "/" + (natural.poll() == graph[4])
                + "/" + (natural.poll() == graph[4]) + "/" + natural.poll());
        System.out.println("custom=" + (custom.poll() == high) + "/" + (custom.poll() == high)
                + "/" + custom.poll() + "/" + custom.poll() + "/" + custom.poll());
        empty.offer("after");
        System.out.println("empty=" + empty.poll() + "/" + empty.poll());
        ObjectStreamClass descriptor = ObjectStreamClass.lookup(PriorityQueue.class);
        System.out.println(descriptor.getSerialVersionUID() + "/" + descriptor.getFields()[0].getName()
                + "/" + descriptor.getFields()[1].getName());
    }

    private static final class Guarded extends PriorityQueue<Item> {
        private static final long serialVersionUID = 31L;
        private transient boolean armed;

        Guarded(Order ordering) {
            super(ordering);
        }

        @Override
        public Object[] toArray() {
            if (armed) throw new AssertionError("PriorityQueue writeObject called a virtual array conversion");
            return super.toArray();
        }
    }

    private static final class Order implements Comparator<Item>, Serializable {
        private static final long serialVersionUID = 47L;
        private Guarded owner;
        private transient int comparisons;
        private transient int sizeDuringRead;

        @Override
        public int compare(Item left, Item right) {
            comparisons++;
            return Integer.compare(right.rank, left.rank);
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            sizeDuringRead = owner.size();
        }
    }

    private static final class Item implements Serializable {
        private static final long serialVersionUID = 61L;
        private final int rank;
        private final Guarded owner;
        private transient int sizeDuringRead;
        private transient int headDuringRead;

        Item(int rank, Guarded owner) {
            this.rank = rank;
            this.owner = owner;
        }

        @Override
        public String toString() {
            return Integer.toString(rank);
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            sizeDuringRead = owner.size();
            Item head = owner.peek();
            headDuringRead = head == null ? -1 : head.rank;
        }
    }

    private static final class Changing implements Comparable<Changing>, Serializable {
        private static final long serialVersionUID = 73L;
        private final int rank;
        private final PriorityQueue<Changing> owner;

        Changing(int rank, PriorityQueue<Changing> owner) {
            this.rank = rank;
            this.owner = owner;
        }

        @Override
        public int compareTo(Changing other) {
            return Integer.compare(rank, other.rank);
        }

        private void writeObject(ObjectOutputStream out) throws IOException {
            out.defaultWriteObject();
            if (rank == 0) owner.poll();
        }
    }
}
