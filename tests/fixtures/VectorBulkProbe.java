import java.util.*;

public class VectorBulkProbe {
    static class Exposed extends Vector<Integer> {
        void erase(int lo, int hi) { removeRange(lo, hi); }
        int revision() { return modCount; }
        boolean released() {
            for (int i = size(); i < elementData.length; i++)
                if (elementData[i] != null) return false;
            return true;
        }
    }
    static class Array extends ArrayList<Integer> {
        void erase(int lo, int hi) { removeRange(lo, hi); }
    }
    static class Failing extends AbstractCollection<Integer> {
        public Iterator<Integer> iterator() { return Collections.emptyIterator(); }
        public int size() { return 0; }
        public boolean contains(Object value) {
            if (Integer.valueOf(3).equals(value)) throw new IllegalStateException();
            return Integer.valueOf(1).equals(value);
        }
    }
    static void attempt(Runnable operation) {
        try { operation.run(); System.out.println("ok"); }
        catch (RuntimeException ex) { System.out.println(ex.getClass().getName()); }
    }
    static void traversal(Exposed v) {
        Spliterator<Integer> right = v.spliterator();
        v.add(5);
        System.out.println(right.getClass().getName() + "/" + right.estimateSize() + "/" + right.characteristics());
        Spliterator<Integer> left = right.trySplit();
        System.out.println(left.estimateSize() + "/" + right.estimateSize());
        left.forEachRemaining(x -> System.out.println("left " + x + "/" + Thread.holdsLock(v)));
        right.tryAdvance(x -> System.out.println("right " + x + "/" + Thread.holdsLock(v)));
        right.forEachRemaining(x -> System.out.println("right " + x));
        System.out.println(right.estimateSize());
        Spliterator<Integer> invalid = v.spliterator();
        invalid.estimateSize();
        v.ensureCapacity(100);
        v.set(0, 42);
        attempt(() -> invalid.tryAdvance(x -> System.out.println("old " + x)));
    }
    public static void main(String[] args) {
        Exposed v = new Exposed();
        v.addAll(Arrays.asList(3, 1, 2, 4));
        v.forEach(x -> System.out.println(x + "/" + Thread.holdsLock(v)));
        v.sort(null);
        System.out.println(v + "/" + v.containsAll(Arrays.asList(2,4)));
        List<Integer> copy = new ArrayList<>(v);
        System.out.println(copy.equals(v) + "/" + v.equals(copy) + "/" + (copy.hashCode() == v.hashCode()));
        attempt(() -> v.removeAll(new Failing()));
        System.out.println(v);
        v.clear();
        v.addAll(Arrays.asList(1,2,3,4));
        traversal(v);
        v.replaceAll(x -> Thread.holdsLock(v) ? x + 1 : 0);
        System.out.println(v);
        int before = v.revision();
        System.out.println(v.removeAll(Arrays.asList(3,4)) + "/" + (v.revision()-before) + "/" + v);
        System.out.println(v.retainAll(Arrays.asList(5,6)) + "/" + v);
        v.addAll(Arrays.asList(7,8,9));
        attempt(() -> v.removeIf(x -> { if (x == 7) throw new IllegalStateException(); return true; }));
        System.out.println(v + "/" + Thread.holdsLock(v));
        v.removeIf(x -> Thread.holdsLock(v) && x % 2 == 0);
        System.out.println(v + "/" + v.released());
        List<Integer> view = v.subList(0, 2);
        System.out.println(view.getClass().getName() + "/" + (view instanceof RandomAccess));
        view.forEach(x -> System.out.println("view " + x + "/" + Thread.holdsLock(v)));
        view.subList(1,2).clear();
        System.out.println(view + "/" + v + "/" + v.released());
        v.erase(0,1);
        System.out.println(v + "/" + v.released());
        attempt(() -> view.size());
        attempt(() -> v.forEach(x -> v.add(99)));
        attempt(() -> v.replaceAll(x -> { v.add(88); return x; }));
        attempt(() -> v.removeIf(null));
        Array a = new Array();
        a.addAll(Arrays.asList(1,2,3,4,null));
        a.erase(1,3);
        System.out.println(a + "/" + a.hashCode() + "/" + a.equals(Arrays.asList(1,4,null)));
        Iterator<Integer> it = a.iterator();
        a.erase(1,1);
        attempt(() -> it.next());
    }
}
