import java.util.ArrayList;
import java.util.ConcurrentModificationException;
import java.util.Iterator;

public class IteratorStepProbe {
    static Iterator<String> saved;
    static int calls;

    static final class Custom extends ArrayList<String> {
        public Iterator<String> iterator() {
            return new Iterator<String>() {
                int n;
                public boolean hasNext() { calls = calls * 10 + 1; return n < 2; }
                public String next() { calls = calls * 10 + 2; n++; return "x"; }
            };
        }
    }

    static int scan(ArrayList<String> list, int mode) {
        int count = 0;
        for (Iterator<String> it = list.iterator(); it.hasNext();) {
            String s = it.next();
            saved = it;
            count += s == null ? 10 : 1;
            if (mode == 1) it.remove();
            if (mode == 2) list.add("extra");
            if (mode == 3) break;
            if (mode == 4) list.remove(1);
        }
        return count;
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    public static void main(String[] args) {
        ArrayList<String> list = new ArrayList<>();
        System.out.println(scan(list, 0));
        list.add(null);
        list.add("two");
        System.out.println(scan(list, 0));
        System.out.println(scan(list, 3));
        System.out.println(saved.next());
        System.out.println(scan(list, 4));
        list.add("two");
        try {
            scan(list, 2);
        } catch (ConcurrentModificationException ex) {
            System.out.println(saved.hasNext());
        }
        System.out.println(scan(list, 1));
        System.out.println(list.size());
        try {
            saved.remove();
        } catch (IllegalStateException ex) {
            System.out.println("removed");
        }
        System.out.println(scan(new Custom(), 0));
        System.out.println(calls);
        list.add("first");
        ((ArrayList)list).add(Integer.valueOf(20));
        list.add("third");
        try {
            scan(list, 0);
        } catch (ClassCastException ex) {
            System.out.println(saved.next());
        }
    }
}
