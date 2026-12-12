import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedList;
import java.util.List;
import java.util.ListIterator;

public class SubListSearchProbe {
    static final class Traced extends LinkedList<Object> {
        int gets, cursors;
        public Object get(int index) { gets++; return super.get(index); }
        public ListIterator<Object> listIterator(int index) {
            cursors++;
            return super.listIterator(index);
        }
    }

    static final class Needle {
        int comparisons;
        public boolean equals(Object value) {
            comparisons++;
            return "a".equals(value);
        }
    }

    static void search(List<?> source, List<?> target) {
        System.out.println(Collections.indexOfSubList(source, target) + "/"
                + Collections.lastIndexOfSubList(source, target));
    }

    static void checkMatches() {
        int checks = 0;
        List<Integer> values = new ArrayList<>();
        for (int i = 0; i < 42; i++) values.add(i % 7 == 0 ? null : (i * i) % 5);
        List<Integer> linked = new LinkedList<>(values);
        for (int width = 0; width <= 10; width++) {
            for (int i = 0; i + width <= values.size(); i++) {
                List<Integer> pattern = values.subList(i, i + width);
                int first = Collections.indexOfSubList(values, pattern);
                int last = Collections.lastIndexOfSubList(values, pattern);
                if (first > i || first < 0 || last < i
                        || first != Collections.indexOfSubList(linked, pattern)
                        || last != Collections.lastIndexOfSubList(linked, pattern)) {
                    throw new AssertionError("search " + width + "/" + i);
                }
                System.out.println(first + "/" + last);
                checks++;
            }
        }
        System.out.println("matches " + checks);
    }

    public static void main(String[] args) throws Exception {
        checkMatches();
        List<Object> small = Arrays.asList("a", null, "a", null, "a");
        search(small, Arrays.asList("a", null, "a"));
        search(small, Collections.emptyList());
        search(Collections.emptyList(), Collections.emptyList());
        search(small, small);
        for (String name : new String[]{"indexOfSubList", "lastIndexOfSubList"}) {
            System.out.println(Collections.class.getMethod(name, List.class, List.class)
                    .invoke(null, small, Collections.singletonList(null)));
        }
        search(small, Arrays.asList(null, null));
        search(small.subList(1, 4), small);
        Needle needle = new Needle();
        for (int size : new int[] {34, 35, 70}) {
            Traced source = new Traced();
            for (int i = 0; i < size; i++) source.add(i % 6 == 5 ? null : "a");
            Traced target = new Traced();
            target.add(needle);
            target.add("a");
            target.add(null);
            search(source, target);
            search(new ArrayList<>(source), target);
            search(source, Collections.singletonList("missing"));
            search(source, Arrays.asList("a", "a", "a", "a", "a", "a"));
            search(source, Collections.emptyList());
            System.out.println(source.gets + "/" + source.cursors + "/" + target.gets
                    + "/" + target.cursors + "/" + needle.comparisons);
            search(source, source.subList(2, 7));
            List<Object> longer = new ArrayList<>(source);
            longer.add("a");
            search(source, longer);
        }
        try {
            Collections.indexOfSubList(null, small);
        } catch (NullPointerException expected) {
            System.out.println("null source");
        }
        try {
            Collections.lastIndexOfSubList(small, null);
        } catch (NullPointerException expected) {
            System.out.println("null target");
        }
    }
}
