import java.lang.ref.WeakReference;
import java.util.IdentityHashMap;

public final class ArrayIdentityProbe {
    static WeakReference<Object[]> temporary() {
        Object[] array = new Object[2];
        System.identityHashCode(array);
        return new WeakReference<>(array);
    }

    public static void main(String[] args) {
        IdentityHashMap<Object, Object> map = new IdentityHashMap<>();
        int[][] arrays = new int[128][2];
        boolean distributed = false;
        for (int[] a : arrays) {
            a[0] = System.identityHashCode(a);
            distributed |= a[0] != arrays[0][0];
            map.put(a, a);
        }
        int outer = arrays.hashCode();
        WeakReference<Object[]> weak = temporary();
        for (int pass = 0; pass < 3; pass++) {
            System.gc();
            if (System.identityHashCode(arrays) != outer) throw new AssertionError("outer");
            for (int[] a : arrays) {
                a[1]++;
                if (a.hashCode() != a[0] || map.get(a) != a) throw new AssertionError("unstable");
            }
        }
        System.out.println(weak.get() == null);
        System.out.println(distributed);
        System.out.println(map.size());
    }
}
