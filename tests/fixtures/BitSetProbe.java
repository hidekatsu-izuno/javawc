import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.BitSet;

public class BitSetProbe {
    static class Derived extends BitSet {
        int calls;
        Derived(int size) { super(size); }
        @Override public void set(int bit) { ++calls; super.set(bit); }
        @Override public void clear(int bit) { ++calls; super.clear(bit); }
        @Override public void set(int from, int to) { ++calls; super.set(from, to); }
        @Override public void clear(int from, int to) { ++calls; super.clear(from, to); }
    }
    static void show(BitSet bits) {
        System.out.println(bits.toString());
        System.out.println(bits.size() + " " + bits.length() + " " + bits.cardinality() + " "
            + bits.isEmpty() + " " + bits.hashCode());
        System.out.println(Arrays.toString(bits.toLongArray()));
        System.out.println(Arrays.toString(bits.toByteArray()));
    }
    static void failure(Runnable operation) {
        try {
            operation.run();
            throw new AssertionError();
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + ": " + e.getMessage());
        }
    }
    public static void main(String[] args) {
        BitSet empty = new BitSet();
        show(empty);
        show((BitSet) empty.clone());
        System.out.println(empty.size());
        BitSet zero = new BitSet(0);
        show(zero);
        BitSet bits = new BitSet(193);
        bits.set(0);
        bits.set(63);
        bits.set(64, 71);
        bits.set(127, true);
        bits.set(128, 131, true);
        bits.set(128, 129, false);
        bits.flip(62, 65);
        bits.flip(129);
        bits.clear(68);
        bits.set(185, 185);
        bits.flip(257, 257);
        bits.clear(192, 300);
        show(bits);
        BitSet stickyClone = (BitSet) bits.clone();
        System.out.println(bits.size() + " " + stickyClone.size() + " " + bits.equals(stickyClone));
        for (int p : new int[]{0, 1, 61, 62, 63, 64, 65, 68, 126, 127, 128, 129, 130, 131, 192, 193, Integer.MAX_VALUE}) {
            System.out.println(p + " " + bits.nextSetBit(p) + " " + bits.nextClearBit(p) + " "
                + bits.previousSetBit(p) + " " + bits.previousClearBit(p) + " " + bits.get(p));
        }
        System.out.println(bits.previousSetBit(-1) + " " + bits.previousClearBit(-1));
        show(bits.get(0, 131));
        show(bits.get(1, 128));
        show(bits.get(63, 131));
        show(bits.get(64, 1000));
        show(bits.get(68, 69));
        show(bits.get(10000, 10000));
        show(bits.get(40, 40));

        BitSet many = new BitSet(33);
        many.set(110);
        many.set(600);
        many.set(191, 257);
        many.flip(600);
        show(many);
        BitSet clone = (BitSet) many.clone();
        System.out.println(clone.equals(many) + " " + many.size() + " " + clone.size());
        clone.clear();
        System.out.println(clone.equals(many) + " " + clone.isEmpty() + " " + many.size());

        long[] longs = {0, 0xFEDCBA9876543210L, 1, 0, 0};
        BitSet fromLongs = BitSet.valueOf(longs);
        longs[1] = 0;
        show(fromLongs);
        byte[] bytes = {1, (byte)0xff, 0, 0, 1, 0, 0, 0, (byte)0x80, 0, 1, 0, 0};
        BitSet fromBytes = BitSet.valueOf(bytes);
        bytes[0] = 2;
        show(fromBytes);
        ByteBuffer buf = ByteBuffer.wrap(bytes).asReadOnlyBuffer();
        buf.position(1);
        buf.limit(12);
        show(BitSet.valueOf(buf));
        System.out.println(buf.position() + " " + buf.limit() + " " + buf.order().toString());
        ByteBuffer direct = ByteBuffer.allocateDirect(bytes.length);
        direct.put(bytes);
        direct.position(1);
        direct.limit(12);
        System.out.println(BitSet.valueOf(buf).equals(BitSet.valueOf(direct)));
        long[] longCopy = fromLongs.toLongArray();
        longCopy[1] = 0;
        byte[] byteCopy = fromBytes.toByteArray();
        byteCopy[0] = 0;
        System.out.println(fromLongs.get(68) + " " + fromBytes.get(0));
        show(BitSet.valueOf(new long[]{0, 0}));
        show(BitSet.valueOf(new byte[]{0, 0}));

        System.out.println(fromBytes.intersects(fromLongs));
        System.out.println(fromBytes.equals(null) + " " + fromBytes.equals("no") + " " + fromBytes.equals(fromBytes));
        clone = (BitSet) fromBytes.clone();
        clone.and(fromLongs);
        show(clone);
        clone = (BitSet) fromBytes.clone();
        clone.or(fromLongs);
        show(clone);
        clone = (BitSet) fromBytes.clone();
        clone.xor(fromLongs);
        show(clone);
        clone.andNot(fromLongs);
        show(clone);
        clone.and(clone);
        clone.or(clone);
        clone.xor(clone);
        show(clone);
        fromLongs.andNot(fromLongs);
        show(fromLongs);

        Derived derived = new Derived(0);
        derived.set(1, true);
        derived.set(2, false);
        derived.set(64, 66, true);
        derived.set(65, 66, false);
        Derived copy = (Derived) derived.clone();
        copy.set(81, true);
        System.out.println(derived.calls + " " + copy.calls + " " + derived + " " + copy);

        failure(() -> new BitSet(-1));
        failure(() -> bits.get(-1));
        failure(() -> bits.clear(-2));
        failure(() -> bits.flip(-3));
        failure(() -> bits.set(-1, -2));
        failure(() -> bits.get(0, -2));
        failure(() -> bits.clear(100, 99));
        failure(() -> bits.nextSetBit(-1));
        failure(() -> bits.previousClearBit(-2));
        failure(() -> bits.intersects(null));
        failure(() -> bits.or(null));
        failure(() -> BitSet.valueOf((long[]) null));
        failure(() -> BitSet.valueOf((byte[]) null));
        failure(() -> BitSet.valueOf((ByteBuffer) null));

        BitSet full = new BitSet();
        full.set(0, 256);
        System.out.println(full.nextClearBit(0) + " " + full.previousClearBit(255));
        full.clear(0, 256);
        show(full);
    }
}
