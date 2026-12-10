import java.util.Arrays;
import java.util.Comparator;

public class ArraysReferenceCompareProbe {
    private static int naturalCalls;
    private static int equalityCalls;
    private static int comparatorCalls;

    private static final class Element implements Comparable<Element> {
        private final int key;

        Element(int key) { this.key = key; }

        @Override public int compareTo(Element other) {
            naturalCalls++;
            return (key - other.key) * 19;
        }

        @Override public boolean equals(Object other) {
            equalityCalls++;
            return other instanceof Element && key == ((Element) other).key;
        }
    }

    private static final Comparator<Element> NULL_LAST = (first, second) -> {
        comparatorCalls++;
        if (first == second) return 0;
        if (first == null) return 37;
        if (second == null) return -37;
        return (second.key - first.key) * 23;
    };

    public static void main(String[] args) {
        Element one = new Element(1);
        Element alsoOne = new Element(1);
        Element two = new Element(2);
        Element four = new Element(4);
        Element[] left = {one, null, one, two, null, four, one};
        Element[] right = {four, alsoOne, two, null, four, alsoOne, one};

        System.out.println("whole-order=" + Arrays.compare(left, left) + "/"
                + Arrays.compare((Element[]) null, (Element[]) null) + "/"
                + Arrays.compare((Element[]) null, right) + "/" + Arrays.compare(left, null)
                + "/" + Arrays.compare(new Element[] {one}, new Element[] {one, two, null, four})
                + "/" + naturalCalls);
        System.out.println("natural-ranges=" + Arrays.compare(left, 2, 6, right, 1, 5) + "/"
                + Arrays.compare(left, 1, 2, right, 0, 1) + "/"
                + Arrays.compare(right, 2, 3, left, 1, 2) + "/"
                + Arrays.compare(left, 3, 4, right, 4, 5) + "/" + naturalCalls);

        System.out.println("equals=" + Arrays.equals(left, 2, 6, right, 1, 5) + "/"
                + Arrays.equals(left, 2, 5, right, 1, 3) + "/"
                + Arrays.equals(new Object[] {one}, new Object[] {alsoOne}) + "/" + equalityCalls);
        System.out.println("mismatch=" + Arrays.mismatch(left, left) + "/"
                + Arrays.mismatch(new Object[] {one, two}, new Object[] {alsoOne, four}) + "/"
                + Arrays.mismatch(left, 2, 6, right, 1, 5) + "/"
                + Arrays.mismatch(left, 2, 6, right, 1, 4) + "/"
                + Arrays.mismatch(left, 3, 4, right, 4, 5) + "/" + equalityCalls);
        System.out.println("empty-ranges=" + Arrays.mismatch(left, 4, 4, right, 3, 3) + "/"
                + Arrays.compare(left, 4, 4, right, 3, 5) + "/"
                + Arrays.mismatch(left, 4, 4, right, 3, 5));

        System.out.println("custom-order=" + Arrays.compare(left, left, NULL_LAST) + "/"
                + Arrays.compare((Element[]) null, right, NULL_LAST) + "/"
                + Arrays.compare(new Element[] {null}, new Element[] {one}, NULL_LAST) + "/"
                + Arrays.compare(left, 2, 6, right, 1, 5, NULL_LAST) + "/"
                + Arrays.compare(left, 3, 4, right, 4, 5, NULL_LAST) + "/" + comparatorCalls);
        System.out.println("custom-mismatch=" + Arrays.mismatch(left, left, NULL_LAST) + "/"
                + Arrays.mismatch(new Element[] {one, one}, new Element[] {one, two}, NULL_LAST) + "/"
                + Arrays.mismatch(left, 2, 6, right, 1, 5, NULL_LAST) + "/"
                + Arrays.mismatch(left, 2, 6, right, 1, 4, NULL_LAST) + "/"
                + Arrays.mismatch(left, 3, 4, right, 4, 5, NULL_LAST) + "/" + comparatorCalls);
        System.out.println("custom-equals=" + Arrays.equals(left, left, NULL_LAST) + "/"
                + Arrays.equals(left, 2, 6, right, 1, 5, NULL_LAST) + "/"
                + Arrays.equals(left, 2, 4, left, 2, 4, NULL_LAST) + "/" + comparatorCalls);

        failure(() -> Arrays.compare(left, 3, 2, null, 0, 0));
        failure(() -> Arrays.mismatch(left, -1, 2, right, 0, 1));
        failure(() -> Arrays.compare(left, 0, 1, right, 0, 8, NULL_LAST));
        failure(() -> Arrays.mismatch(left, 0, 1, right, 3, 2, NULL_LAST));
        failure(() -> Arrays.mismatch((Object[]) null, null));
        failure(() -> Arrays.mismatch(null, left, NULL_LAST));
        failure(() -> Arrays.compare(left, left, null));
        failure(() -> Arrays.mismatch(left, 3, 2, null, 0, 0, null));
        failure(ArraysReferenceCompareProbe::compareIncompatible);
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    private static void compareIncompatible() {
        Arrays.compare(new Comparable[] {"text"}, new Comparable[] {Integer.valueOf(12)});
    }

    private static void failure(Runnable operation) {
        try {
            operation.run();
            throw new AssertionError();
        } catch (RuntimeException expected) {
            String detail = expected instanceof NullPointerException || expected instanceof ClassCastException
                    ? "" : "/" + expected.getMessage();
            System.out.println(expected.getClass().getSimpleName() + detail);
        }
    }
}
