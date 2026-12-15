// Class literals do not initialize their targets until the constructor runs.
public class ArchiveClassArrayProbe {
    public static class First {
        static { System.out.println("init first"); }
        public First() {}
    }
    public static class Second {
        static { System.out.println("init second"); }
        public Second() {}
    }
    public static void main(String[] args) throws Exception {
        Class<?>[] choices = {First.class, Second.class, First.class};
        Class<?>[] alias = choices;
        System.out.println("before constructors");
        for (Class<?> type : alias) {
            Object value = type.getDeclaredConstructor().newInstance();
            System.out.println(value.getClass().getName());
        }
    }
}
