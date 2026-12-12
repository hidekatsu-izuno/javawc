public class BranchReflectionFallbackProbe {
    public static class First {
        public static String mixedChoice() { return "first"; }
        public static String reverseChoice() { return "first"; }
        public static String loopChoice() { return "first"; }
        public static String catchChoice() { return "first"; }
    }
    public static class Second {
        public static String mixedChoice() { return "second"; }
        public static String reverseChoice() { return "second"; }
        public static String loopChoice() { return "second"; }
        public static String catchChoice() { return "second"; }
    }
    public static class Third {
        public static String mixedChoice() { return "third"; }
        public static String reverseChoice() { return "third"; }
        public static String loopChoice() { return "third"; }
        public static String catchChoice() { return "third"; }
    }
    private static void mixed(boolean choose, Class<?> dynamic) throws Exception {
        Class<?> value = choose ? First.class : dynamic;
        System.out.println("mixed " + value.getMethod("mixedChoice").invoke(null));
        Class<?> reversed = choose ? dynamic : Second.class;
        System.out.println("reversed " + reversed.getMethod("reverseChoice").invoke(null));
    }
    private static void loop() throws Exception {
        Class<?> current = First.class;
        for (int i = 0; i < 3; i++) {
            System.out.println("loop " + current.getMethod("loopChoice").invoke(null));
            current = i == 0 ? Second.class : Third.class;
        }
    }
    private static void handler(boolean choose) throws Exception {
        Class<?> current = Second.class;
        try {
            if (choose) throw new IllegalStateException();
            current = Third.class;
            throw new IllegalStateException();
        } catch (IllegalStateException expected) {
            System.out.println("caught " + current.getMethod("catchChoice").invoke(null));
        }
    }
    public static void main(String[] args) throws Exception {
        mixed(true, Third.class);
        mixed(false, Third.class);
        loop();
        handler(true);
        handler(false);
    }
}
