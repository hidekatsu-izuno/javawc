import java.util.NoSuchElementException;
import java.util.OptionalInt;

public class OptionalIntModernProbe {
    public static void main(String[] args) {
        OptionalInt absent = OptionalInt.empty();
        OptionalInt present = OptionalInt.of(-91);
        int[] branches = {0};
        absent.ifPresentOrElse(null, () -> branches[0] = 64);
        present.ifPresentOrElse(value -> System.out.println("action=" + value), null);
        present.ifPresentOrElse(value -> branches[0] += value, null);
        System.out.println("branches=" + branches[0] + "|" + absent.isEmpty()
                + "|" + present.isEmpty() + "|" + present.orElseThrow());
        try {
            absent.orElseThrow();
        } catch (NoSuchElementException expected) {
            System.out.println("empty=" + expected.getMessage());
        }
        try {
            present.ifPresentOrElse(null, () -> System.out.println("wrong branch"));
        } catch (NullPointerException expected) {
            System.out.println("null action");
        }
        try {
            absent.ifPresentOrElse(value -> System.out.println("wrong action"), null);
        } catch (NullPointerException expected) {
            System.out.println("null empty action");
        }
    }
}
