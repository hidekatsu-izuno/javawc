import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.ObjectStreamField;
import java.util.Arrays;
import java.util.BitSet;

public class SerializedBitSetProbe {
    public static void main(String[] args) throws Exception {
        if (args[0].equals("emit")) {
            BitSet ordinaryEmpty = new BitSet();
            BitSet explicitEmpty = new BitSet(255);
            BitSet sticky = new BitSet(256);
            sticky.set(63);
            sticky.set(130);
            BitSet grown = new BitSet(64);
            grown.set(1);
            grown.set(128);
            grown.clear(128);
            BitSet fullCapacity = new BitSet(192);
            fullCapacity.set(1);
            fullCapacity.set(130);
            BitSet sparse = BitSet.valueOf(new long[] {Long.MIN_VALUE, 0L, 5L, 0L});
            Derived derived = new Derived();
            derived.set(65);
            derived.self = derived;
            derived.armed = true;
            if (ordinaryEmpty.size() != 64 || grown.size() != 192) {
                throw new AssertionError("unexpected initial capacity");
            }
            write(new Object[] {ordinaryEmpty, explicitEmpty, sticky, grown, fullCapacity,
                                sparse, derived, sticky});
            if (ordinaryEmpty.size() != 0 || grown.size() != 64 || sticky.size() != 256) {
                throw new AssertionError("writeObject did not trim non-sticky storage");
            }
            return;
        }
        try (ObjectInputStream in = new ObjectInputStream(System.in)) {
            Object[] values = (Object[]) in.readObject();
            if (args[0].equals("repack")) {
                ((BitSet) values[4]).clear(130);
                write(values);
            } else {
                check(values);
            }
        }
    }

    private static void write(Object[] values) throws IOException {
        try (ObjectOutputStream out = new ObjectOutputStream(System.out)) {
            out.writeObject(values);
        }
    }

    private static void check(Object[] values) {
        for (int index = 0; index < values.length - 1; index++) {
            BitSet set = (BitSet) values[index];
            System.out.println(set + "/" + set.size() + "/" + set.length() + "/"
                    + set.cardinality() + "/" + Arrays.toString(set.toLongArray()));
        }
        Derived derived = (Derived) values[6];
        System.out.println("identity=" + (values[2] == values[7]) + "/" + (derived.self == derived)
                + "/" + derived.capacityDuringRead);
        BitSet sticky = (BitSet) values[2];
        sticky.clear(130);
        BitSet stickyClone = (BitSet) sticky.clone();
        BitSet recovered = (BitSet) values[4];
        recovered.clear(130);
        int beforeClone = recovered.size();
        BitSet compact = (BitSet) recovered.clone();
        compact.flip(64);
        System.out.println("clone=" + sticky.size() + "/" + stickyClone.size() + "/"
                + beforeClone + "/" + recovered.size() + "/" + compact.size() + "/" + compact);
        ObjectStreamClass descriptor = ObjectStreamClass.lookup(BitSet.class);
        ObjectStreamField field = descriptor.getFields()[0];
        System.out.println(descriptor.getSerialVersionUID() + "/" + field.getName() + "/"
                + field.getTypeString());
    }

    private static final class Derived extends BitSet {
        private static final long serialVersionUID = 19L;
        private Derived self;
        private transient boolean armed;
        private transient int capacityDuringRead;

        Derived() {
            super(129);
        }

        @Override
        public long[] toLongArray() {
            if (armed) throw new AssertionError("BitSet writeObject called a virtual method");
            return super.toLongArray();
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            capacityDuringRead = size();
        }
    }
}
