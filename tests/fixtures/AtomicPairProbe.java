import java.util.concurrent.atomic.AtomicMarkableReference;
import java.util.concurrent.atomic.AtomicStampedReference;

public class AtomicPairProbe {
    static final class ReadOnly extends AtomicStampedReference<Object> {
        ReadOnly() { super(null, 0); }

        @Override
        public boolean compareAndSet(Object expected, Object next, int stamp, int nextStamp) {
            return false;
        }
    }

    static void invalidHolder(Runnable action) {
        try {
            action.run();
            throw new AssertionError("invalid holder accepted");
        } catch (NullPointerException | ArrayIndexOutOfBoundsException expected) {
            System.out.println(expected.getClass().getName() + "/" + expected.getMessage());
        }
    }

    public static void main(String[] args) {
        String a = new String("equal");
        String b = new String("equal");
        System.out.println(a.equals(b) && a != b);

        AtomicMarkableReference<String> m = new AtomicMarkableReference<>(a, true);
        boolean[] marks = {false, true};
        System.out.println((m.get(marks) == a) + "/" + marks[0] + "/" + marks[1]);
        System.out.println(m.attemptMark(b, false));
        System.out.println(m.compareAndSet(a, b, false, true));
        System.out.println(m.compareAndSet(b, a, true, false));
        System.out.println(m.weakCompareAndSet(a, b, true, false));
        System.out.println((m.getReference() == b) + "/" + m.isMarked());
        System.out.println(m.attemptMark(b, true));
        System.out.println(m.attemptMark(b, true));
        System.out.println(m.compareAndSet(b, null, true, false));
        System.out.println(m.attemptMark(null, true));
        System.out.println((m.get(marks) == null) + "/" + marks[0]);
        m.set(a, false);
        System.out.println((m.get(marks) == a) + "/" + marks[0]);
        invalidHolder(() -> m.get(null));
        invalidHolder(() -> m.get(new boolean[0]));

        AtomicStampedReference<String> s = new AtomicStampedReference<>(null, -1);
        int[] stamps = {0, 11};
        System.out.println((s.get(stamps) == null) + "/" + stamps[0] + "/" + stamps[1]);
        System.out.println(s.attemptStamp(null, Integer.MIN_VALUE));
        System.out.println(s.weakCompareAndSet(null, a, Integer.MIN_VALUE, 42));
        System.out.println(s.compareAndSet(b, a, 42, 0));
        System.out.println(s.compareAndSet(a, b, 41, 40));
        System.out.println(s.attemptStamp(b, 0));
        System.out.println((s.getReference() == a) + "/" + s.getStamp());
        System.out.println(s.compareAndSet(a, a, 42, 42));
        System.out.println(s.compareAndSet(a, b, 42, Integer.MAX_VALUE));
        System.out.println((s.get(stamps) == b) + "/" + stamps[0]);
        s.set(null, -7);
        invalidHolder(() -> s.get(null));
        invalidHolder(() -> s.get(new int[0]));
        System.out.println((s.getReference() == null) + "/" + s.getStamp());
        System.out.println(new ReadOnly().weakCompareAndSet(null, b, 0, 1));
    }
}
