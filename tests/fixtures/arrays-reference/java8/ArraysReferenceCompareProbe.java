import java.util.Arrays;
import java.util.Comparator;

public class ArraysReferenceCompareProbe {
    private static int calls;

    private static final class LegacyElement {
        @Override public boolean equals(Object other) {
            calls++;
            return this == other;
        }
    }

    public static void main(String[] args) {
        LegacyElement same = new LegacyElement();
        Object[] first = {same, null};
        Object[] second = {same, null};
        System.out.println("legacy-equals=" + Arrays.equals(first, first)
                + "/" + Arrays.equals(first, second) + "/" + calls + "/" + Arrays.equals(first, null));
        missing("compare", Comparable[].class, Comparable[].class);
        missing("mismatch", Object[].class, Object[].class);
        missing("equals", Object[].class, Object[].class, Comparator.class);
    }

    private static void missing(String name, Class<?>... arguments) {
        try {
            Arrays.class.getMethod(name, arguments);
            throw new AssertionError(name);
        } catch (NoSuchMethodException expected) {
            System.out.println(name + "=absent");
        }
    }
}
