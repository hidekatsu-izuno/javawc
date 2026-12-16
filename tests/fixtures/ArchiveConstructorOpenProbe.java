// Both arrays escape to a callee. Pruning the replacement constructor
// or treating the original class name as permanent would change the output.
@SuppressWarnings("deprecation")
public class ArchiveConstructorOpenProbe {
    public static class Original {}
    public static class Replacement {
        public Replacement() {}
        public Replacement(int value) { System.out.println("argument=" + value); }
    }

    private static void replace(String[] names, Class<?>[] types) {
        names[0] = Replacement.class.getName();
        types[0] = Replacement.class;
    }

    public static void main(String[] args) throws Exception {
        String[] names = {Original.class.getName()};
        Class<?>[] types = {Original.class};
        replace(names, types);
        for (String name : names) {
            System.out.println(Class.forName(name).newInstance().getClass().getName());
        }
        for (Class<?> type : types) {
            System.out.println(type.getDeclaredConstructor().newInstance().getClass().getName());
            // An unrestricted lookup must still find overloads after a no-arg call.
            type.getDeclaredConstructor(int.class).newInstance(42);
        }
    }
}
