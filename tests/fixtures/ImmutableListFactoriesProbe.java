import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;

public final class ImmutableListFactoriesProbe {
    private static void outcome(String label, Runnable test) {
        try {
            test.run();
            System.out.println(label + " ok");
        } catch (RuntimeException failure) {
            System.out.println(label + " " + failure.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) {
        List<List<Integer>> overloads = Arrays.asList(
                List.<Integer>of(), List.of(1), List.of(1, 2), List.of(1, 2, 3), List.of(1, 2, 3, 4),
                List.of(1, 2, 3, 4, 5), List.of(1, 2, 3, 4, 5, 6), List.of(1, 2, 3, 4, 5, 6, 7),
                List.of(1, 2, 3, 4, 5, 6, 7, 8), List.of(1, 2, 3, 4, 5, 6, 7, 8, 9),
                List.of(1, 2, 3, 4, 5, 6, 7, 8, 9, 10), List.of(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11));
        System.out.println("overloads " + overloads);
        System.out.println("types " + List.of().getClass().getSimpleName()
                + "/" + List.of(1).getClass().getSimpleName()
                + "/" + List.of(1, 2, 3).getClass().getSimpleName());
        System.out.println("shared empty " + (List.of() == List.of(new Object[0]))
                + "/" + (List.of() == List.copyOf(Collections.emptyList())));
        String[] input = {"a", "b", "c"};
        List<String> fromArray = List.of(input);
        input[0] = "new";
        System.out.println("array snapshot " + fromArray + " " + fromArray.toArray().getClass().getName());
        System.out.println("factory reuse " + (List.copyOf(fromArray) == fromArray));
        List<String> small = List.of(new String[] {"x", "y"});
        System.out.println("small array " + small.getClass().getSimpleName()
                + "/" + (List.copyOf(small) == small));
        List<String> mutable = new ArrayList<>(Arrays.asList("m", "n"));
        List<String> copy = List.copyOf(Collections.unmodifiableList(mutable));
        mutable.set(0, "changed");
        System.out.println("collection snapshot " + copy + " " + mutable);
        outcome("null array", () -> List.of((String[]) null));
        outcome("null element in array", () -> List.of(new String[] {"a", null}));
        outcome("null element in collection", () -> List.copyOf(Arrays.asList("a", null)));
        outcome("null element in overload", () -> List.of("a", "b", "c", null));
        outcome("null lookup", () -> List.of(1, 2, 3).contains(null));
        outcome("single null lookup", () -> List.of(1).indexOf(null));
        outcome("immutable clear", () -> copy.clear());
        System.out.println("legacy singleton " + Collections.singletonList(null).contains(null));
    }
}
