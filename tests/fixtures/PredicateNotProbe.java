import java.util.function.Predicate;

public class PredicateNotProbe {
    public static void main(String[] args) {
        Predicate<Object> target = new Predicate<Object>() {
            @Override
            public boolean test(Object value) { return false; }

            @Override
            public Predicate<Object> negate() { return value -> "override".equals(value); }
        };

        System.out.println(Predicate.not(target).test("override") + "|" + Predicate.not(target).test("ordinary"));
        System.out.println(Predicate.not(String::isEmpty).test("test") + "|" + Predicate.not(String::isEmpty).test(""));
        try {
            Predicate.not(null);
        } catch (NullPointerException expected) {
            System.out.println("null not");
        }
    }
}
