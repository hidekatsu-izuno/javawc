import java.util.List;

public class GenericClassTextProbe<X extends Number & Comparable<X>, Y extends List<? super X>> {
    private static abstract class Nested<T> {}
    protected interface View<T extends Comparable<? extends T>> {}
    public @interface Mark {}
    public enum Color { RED }

    public static void main(String[] args) {
        Class<?>[] types = {
            GenericClassTextProbe.class, GenericClassTextProbe[][].class,
            Nested.class, View.class, View[].class, Mark.class, Color.class,
            String.class, String[].class, int.class, int[][].class, void.class
        };
        for (Class<?> type : types) {
            System.out.println(type.toGenericString());
        }
    }
}
